import type { ComponentChildren } from 'preact';
import { useEffect, useLayoutEffect, useRef, useState } from 'preact/hooks';

/** One line of a menu, or `'sep'` for the thin line between groups. `items` makes it open a menu of its own to the side. */
export type MenuItem =
  | 'sep'
  | { label: ComponentChildren; key?: string; run?: () => void; disabled?: boolean; items?: MenuItem[] };

interface Props {
  x: number;
  y: number;
  items: MenuItem[];
  onClose: () => void;
}

/** The lines that can be picked (not the separators), as positions in the list. */
const pickable = (items: MenuItem[]) => items.map((item, at) => (item !== 'sep' && !item.disabled ? at : -1)).filter(at => at >= 0);

/**
 * A right click menu as in Visual Studio Code: a dark panel, one line for each choice with its keyboard shortcut at the right edge, thin lines between groups, and a
 * flyout for a choice that opens more. It is moved to stay inside the window, and can be used from the keyboard: Up and Down move, Right opens a flyout, Left or Escape
 * closes it, Enter picks.
 */
export function ContextMenu({ x, y, items, onClose }: Props) {
  return <Panel x={x} y={y} items={items} onClose={onClose} root />;
}

function Panel({ x, y, items, onClose, root, onBack }: Props & { root?: boolean; onBack?: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState({ x, y });
  const [active, setActive] = useState(-1);
  const [open, setOpen] = useState(-1);

  /* Kept inside the window: the panel is measured once it is drawn, and moved up or left when it would run out. A flyout that would run out on the right opens on the left. */
  useLayoutEffect(() => {
    const element = box.current;

    if (!element) return;

    const { width, height } = element.getBoundingClientRect();
    let left = x;
    let top = y;

    if (left + width > window.innerWidth - 4) left = root ? Math.max(4, window.innerWidth - width - 4) : Math.max(4, x - width - (element.parentElement?.getBoundingClientRect().width ?? 0));
    if (top + height > window.innerHeight - 4) top = Math.max(4, window.innerHeight - height - 4);

    setAt({ x: left, y: top });
  }, [x, y]);

  /* Only the panel that is the innermost open one listens to the keys. */
  useEffect(() => {
    if (open >= 0) return;

    const keys = pickable(items);

    const handler = (event: KeyboardEvent) => {
      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        event.preventDefault();
        event.stopPropagation();

        if (keys.length === 0) return;

        const at = keys.indexOf(active);
        const next = event.key === 'ArrowDown' ? (at + 1) % keys.length : (at - 1 + keys.length) % keys.length;

        setActive(keys[at < 0 && event.key === 'ArrowUp' ? keys.length - 1 : next]);
      } else if (event.key === 'Enter' || event.key === ' ' || event.key === 'ArrowRight') {
        const item = items[active];

        if (!item || item === 'sep' || item.disabled) return;

        event.preventDefault();
        event.stopPropagation();

        if (item.items) setOpen(active);
        else if (event.key !== 'ArrowRight') { onClose(); item.run?.(); }
      } else if (event.key === 'ArrowLeft' && onBack) {
        event.preventDefault();
        event.stopPropagation();
        onBack();
      }
    };

    window.addEventListener('keydown', handler, true);
    return () => window.removeEventListener('keydown', handler, true);
  }, [items, active, open, onBack]);

  return (
    <div class={'menu vsc-menu' + (root ? '' : ' vsc-sub')} ref={box} style={{ left: at.x, top: at.y }} role="menu" onClick={event => event.stopPropagation()} onContextMenu={event => event.preventDefault()}>
      {items.map((item, index) => {
        if (item === 'sep') return <div key={index} class="vsc-sep" role="separator" />;

        const here = active === index;

        return (
          <div
            key={index}
            role="menuitem"
            aria-disabled={item.disabled ? 'true' : undefined}
            class={'vsc-item' + (here ? ' active' : '') + (item.disabled ? ' disabled' : '')}
            onMouseEnter={() => { setActive(index); setOpen(item.items && !item.disabled ? index : -1); }}
            onClick={() => { if (item.disabled || item.items) return; onClose(); item.run?.(); }}
          >
            <span class="vsc-label">{item.label}</span>
            {item.key && <span class="vsc-key">{item.key}</span>}
            {item.items && <span class="vsc-arrow">›</span>}
            {item.items && open === index && <Panel x={at.x + (box.current?.getBoundingClientRect().width ?? 220) - 4} y={at.y + (box.current ? (box.current.children[index] as HTMLElement).offsetTop - 4 : 0)} items={item.items} onClose={onClose} onBack={() => setOpen(-1)} />}
          </div>
        );
      })}
    </div>
  );
}
