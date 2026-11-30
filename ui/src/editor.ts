/**
 * The code editor (Monaco). Three things are added to it: JSON Schemas per file, so it completes and explains names from what the game has; the Rust checks' problems
 * as squiggles; and their repairs as quick fixes (the lightbulb).
 */
import * as monaco from 'monaco-editor/esm/vs/editor/editor.api';
import 'monaco-editor/esm/vs/editor/editor.all.js';
import 'monaco-editor/esm/vs/language/json/monaco.contribution';
import editorWorker from 'monaco-editor/esm/vs/editor/editor.worker?worker';
import jsonWorker from 'monaco-editor/esm/vs/language/json/json.worker?worker';
import type { Diagnostic, QuickFix } from './types';

(self as unknown as { MonacoEnvironment: unknown }).MonacoEnvironment = {
  getWorker: (_id: string, label: string) => (label === 'json' ? new jsonWorker() : new editorWorker())
};

export { monaco };

/* In development the editor is reachable from the console, to look at its models and markers. */
if (import.meta.env.DEV) (window as unknown as { __monaco: typeof monaco }).__monaco = monaco;

const OWNER = 'pack';

monaco.editor.defineTheme('ph-dark', {
  base: 'vs-dark',
  inherit: true,
  rules: [
    { token: 'string.key.json', foreground: 'd9a8e8' },
    { token: 'string.value.json', foreground: '9fd3a0' },
    { token: 'number', foreground: '7cc4f4' },
    { token: 'keyword.json', foreground: 'f2a65a' }
  ],
  colors: {
    'editor.background': '#1b1c1f',
    'editor.lineHighlightBackground': '#25262a',
    'editorGutter.background': '#1b1c1f',
    'editorLineNumber.foreground': '#555963',
    'editorLineNumber.activeForeground': '#9aa0ab',
    'editor.selectionBackground': '#38405f',
    'editorWidget.background': '#2b2d31',
    'editorSuggestWidget.background': '#2b2d31',
    'editorSuggestWidget.selectedBackground': '#38405f',
    'scrollbarSlider.background': '#44474e80'
  }
});

monaco.languages.json.jsonDefaults.setDiagnosticsOptions({ validate: false, allowComments: false, enableSchemaRequest: false, schemas: [] });

/* ---------- Schemas ---------- */

const schemas = new Map<string, { uri: string; fileMatch: string[]; schema: object }>();

function pushSchemas(): void {
  monaco.languages.json.jsonDefaults.setDiagnosticsOptions({ validate: false, allowComments: false, enableSchemaRequest: false, schemas: [...schemas.values()] });
}

/** Tells the editor which schema a file is written to. The schema only drives completion and hover help: problems come from the Rust checks. */
export function setSchema(rel: string, schema: object | null): void {
  const uri = uriOf(rel).toString();

  if (schema) schemas.set(rel, { uri: 'schema://' + rel, fileMatch: [uri], schema });
  else schemas.delete(rel);

  pushSchemas();
}

export function forgetSchema(rel: string): void {
  if (schemas.delete(rel)) pushSchemas();
}

/* ---------- Models ---------- */

export function uriOf(rel: string): monaco.Uri {
  return monaco.Uri.from({ scheme: 'pack', path: '/' + rel });
}

function languageOf(rel: string): string {
  return rel.endsWith('.json') || rel.endsWith('.mcmeta') || rel.endsWith('.strutscene') ? 'json' : 'plaintext';
}

/** The model of a file, made when it is first opened. */
export function modelFor(rel: string, text: string): monaco.editor.ITextModel {
  const uri = uriOf(rel);

  return monaco.editor.getModel(uri) ?? monaco.editor.createModel(text, languageOf(rel), uri);
}

export function dropModel(rel: string): void {
  monaco.editor.getModel(uriOf(rel))?.dispose();
}

/* ---------- Problems and their repairs ---------- */

const fixes = new Map<string, { title: string; replacement: string }>();

const keyOf = (uri: string, line: number, column: number, code: string): string => `${uri}|${line}:${column}|${code}`;

const severityOf = { error: monaco.MarkerSeverity.Error, warning: monaco.MarkerSeverity.Warning, info: monaco.MarkerSeverity.Info };

/** The certain repairs of each open file with where they go, for "fix all" in the lightbulb. */
const certainFixes = new Map<string, { range: [number, number, number, number]; fix: QuickFix }[]>();

/** Shows a file's problems as squiggles. */
export function showProblems(rel: string, problems: Diagnostic[]): void {
  const model = monaco.editor.getModel(uriOf(rel));

  if (!model) return;

  const uri = model.uri.toString();

  for (const key of [...fixes.keys()]) if (key.startsWith(uri + '|')) fixes.delete(key);

  certainFixes.set(uri, problems.filter(p => p.fix?.safe).map(p => ({ range: [p.line, p.column, p.end_line, p.end_column] as [number, number, number, number], fix: p.fix! })));

  monaco.editor.setModelMarkers(model, OWNER, problems.map(p => {
    if (p.fix) fixes.set(keyOf(uri, p.line, p.column, p.code), p.fix);

    return {
      severity: severityOf[p.severity],
      message: p.message,
      code: p.code,
      source: 'pack',
      startLineNumber: p.line,
      startColumn: p.column,
      endLineNumber: p.end_line,
      endColumn: p.end_column
    };
  }));
}

/** The certain repairs of a file, one for each place (two problems on the same text would be two edits of the same range). */
function certainOf(model: monaco.editor.ITextModel) {
  return (certainFixes.get(model.uri.toString()) ?? []).filter((one, at, all) => all.findIndex(other => other.range[0] === one.range[0] && other.range[1] === one.range[1]) === at);
}

/* Ignoring a problem is done by the workspace (it keeps the rules and checks again); the lightbulb only asks. */
let ignoreHandler: ((rel: string, code: string, message: string, how: 'one' | 'file' | 'kind') => void) | null = null;

export function onIgnore(handler: typeof ignoreHandler): void {
  ignoreHandler = handler;
}

monaco.editor.registerCommand('pc.ignore', (_accessor, rel: string, code: string, message: string, how: 'one' | 'file' | 'kind') => ignoreHandler?.(rel, code, message, how));

monaco.languages.registerCodeActionProvider('json', {
  provideCodeActions(model, _range, context) {
    const actions: monaco.languages.CodeAction[] = [];
    /* Two problems can sit on the same text and say the same thing (a clip two roles disagree with the layout about): each choice is offered once. */
    const offered = new Set<string>();
    const offer = (key: string, action: monaco.languages.CodeAction) => {
      if (offered.has(key)) return;

      offered.add(key);
      actions.push(action);
    };
    const own = context.markers.filter(m => m.source === 'pack');
    const distinct = (code: string) => new Set(own.filter(m => (typeof m.code === 'string' ? m.code : m.code?.value ?? '') === code).map(m => m.message)).size;

    for (const marker of context.markers) {
      const code = typeof marker.code === 'string' ? marker.code : marker.code?.value ?? '';
      const fix = fixes.get(keyOf(model.uri.toString(), marker.startLineNumber, marker.startColumn, code));

      /* Any problem of the pack's checks can be set aside from here too (Alt+Enter): just this one, its kind in this file, or its kind in the project. */
      if (marker.source === 'pack' && code) {
        const rel = model.uri.path.replace(/^\//, '');
        /* With several different problems of one kind in view, "this problem" says which. */
        const which = distinct(code) > 1 ? ` (${marker.message.slice(0, 44)}${marker.message.length > 44 ? '…' : ''})` : '';

        for (const [how, title] of [['one', `Ignore this problem${which}`], ['file', `Ignore "${code}" in this file`], ['kind', `Ignore "${code}" in this project`]] as const) {
          offer(`ignore|${how}|${code}|${how === 'one' ? marker.message : ''}`, { title, kind: 'quickfix', diagnostics: [marker], command: { id: 'pc.ignore', title, arguments: [rel, code, marker.message, how] } });
        }
      }

      if (!fix) continue;

      offer(`fix|${fix.title}|${marker.startLineNumber}:${marker.startColumn}-${marker.endLineNumber}:${marker.endColumn}|${fix.replacement}`, {
        title: fix.title,
        kind: 'quickfix',
        isPreferred: true,
        diagnostics: [marker],
        edit: {
          edits: [{
            resource: model.uri,
            versionId: model.getVersionId(),
            textEdit: { range: new monaco.Range(marker.startLineNumber, marker.startColumn, marker.endLineNumber, marker.endColumn), text: fix.replacement }
          }]
        }
      });
    }

    /* Like "fix all problems of this kind in the file": every certain repair at once, when there is more than one. */
    const every = certainOf(model);

    if (every.length > 1) {
      actions.push({
        title: `Fix all certain problems in this file (${every.length})`,
        kind: 'source.fixAll',
        edit: { edits: every.map(one => ({ resource: model.uri, versionId: model.getVersionId(), textEdit: { range: new monaco.Range(...one.range), text: one.fix.replacement } })) }
      });
    }

    return { actions, dispose() {} };
  }
});

export function create(host: HTMLElement): monaco.editor.IStandaloneCodeEditor {
  const editor = monaco.editor.create(host, {
    theme: 'ph-dark',
    automaticLayout: true,
    fontFamily: "'Cascadia Code', Consolas, monospace",
    fontSize: 13,
    minimap: { enabled: true, scale: 1 },
    scrollBeyondLastLine: false,
    renderWhitespace: 'selection',
    tabSize: 2,
    insertSpaces: true,
    quickSuggestions: { strings: true, other: true, comments: false },
    suggest: { showWords: false },
    bracketPairColorization: { enabled: true },
    guides: { indentation: true },
    smoothScrolling: true,
    padding: { top: 8 }
  });

  /* Alt+Enter shows what can be done about the problem under the cursor, as in IntelliJ IDEA (Ctrl+. does the same, as in Visual Studio Code). */
  editor.addAction({
    id: 'pc.quick-fix',
    label: 'Show fixes for the problem here',
    keybindings: [monaco.KeyMod.Alt | monaco.KeyCode.Enter],
    contextMenuGroupId: '1_modification',
    contextMenuOrder: 0.5,
    run: ed => { ed.trigger('keyboard', 'editor.action.quickFix', {}); }
  });

  /* Ctrl+Alt+Enter makes every certain repair of the file at once. */
  editor.addAction({
    id: 'pc.fix-all',
    label: 'Fix all certain problems in this file',
    keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyMod.Alt | monaco.KeyCode.Enter],
    contextMenuGroupId: '1_modification',
    contextMenuOrder: 0.6,
    run: ed => {
      const model = ed.getModel();
      const every = model ? certainOf(model) : [];

      if (every.length === 0) return;

      ed.pushUndoStop();
      ed.executeEdits('pc-fix-all', every.map(one => ({ range: new monaco.Range(...one.range), text: one.fix.replacement })));
      ed.pushUndoStop();
    }
  });

  return editor;
}
