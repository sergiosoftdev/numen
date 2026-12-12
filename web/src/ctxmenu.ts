import { emblem } from './emblem';
import { icon } from './icons';
import { sfx } from './sfx';

export interface CtxItem {
  icon?: string;
  label?: string;
  hint?: string;
  danger?: boolean;
  disabled?: boolean;
  /** Separador con título opcional en vez de una acción. */
  section?: string;
  onSelect?: () => void;
}

export interface CtxData {
  title: string;
  sub?: string;
  kingdom?: number;
  items: CtxItem[];
}

/** Menú contextual del botón derecho: aparece junto al cursor, se anima y se cierra solo al hacer clic fuera. */
export class ContextMenu {
  private readonly el: HTMLDivElement;
  private items: CtxItem[] = [];

  constructor() {
    this.el = document.createElement('div');
    this.el.className = 'ctx panel';
    this.el.hidden = true;
    document.body.append(this.el);
    this.el.addEventListener('contextmenu', (e) => e.preventDefault());
    this.el.addEventListener('pointerup', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLElement>('[data-i]');
      if (!b || b.hasAttribute('disabled')) return;
      const it = this.items[Number(b.dataset.i)];
      sfx.click();
      this.hide(true);
      it?.onSelect?.();
    });
    addEventListener(
      'pointerdown',
      (e) => {
        if (!this.el.hidden && !this.el.contains(e.target as Node)) this.hide();
      },
      true,
    );
    addEventListener('keydown', (e) => {
      if (e.key === 'Escape') this.hide();
    });
    addEventListener('wheel', () => this.hide(), { passive: true });
    addEventListener('blur', () => this.hide());
  }

  get isOpen() {
    return !this.el.hidden;
  }

  show(x: number, y: number, data: CtxData) {
    this.items = data.items;
    const head = `<header class="ctx-head">${data.kingdom !== undefined ? emblem(data.kingdom, 1) : `<span class="ctx-ico">${icon('target', 18)}</span>`}
      <span><b>${data.title}</b>${data.sub ? `<small>${data.sub}</small>` : ''}</span></header>`;
    const rows = data.items
      .map((it, i) =>
        it.section !== undefined
          ? `<div class="ctx-sec">${it.section}</div>`
          : `<button class="ctx-item${it.danger ? ' danger' : ''}" data-i="${i}" ${it.disabled ? 'disabled' : ''}>
              <span class="ctx-ic">${it.icon ? icon(it.icon, 16) : ''}</span><span class="ctx-lb">${it.label ?? ''}</span>${it.hint ? `<small>${it.hint}</small>` : ''}
            </button>`,
      )
      .join('');
    this.el.innerHTML = head + `<div class="ctx-list">${rows}</div>`;
    this.el.classList.remove('ctx-out');
    this.el.style.visibility = 'hidden';
    this.el.hidden = false;
    const w = this.el.offsetWidth;
    const h = this.el.offsetHeight;
    const left = Math.max(8, Math.min(x, innerWidth - w - 8));
    const top = Math.max(8, Math.min(y, innerHeight - h - 8));
    this.el.style.left = `${left}px`;
    this.el.style.top = `${top}px`;
    this.el.style.transformOrigin = `${x - left}px ${y - top}px`;
    this.el.style.visibility = '';
    this.el.classList.remove('ctx-in');
    void this.el.offsetWidth;
    this.el.classList.add('ctx-in');
    sfx.open();
  }

  hide(silent = false) {
    if (this.el.hidden) return;
    if (!silent) sfx.close();
    this.el.classList.add('ctx-out');
    setTimeout(() => {
      if (this.el.classList.contains('ctx-out')) {
        this.el.hidden = true;
        this.el.classList.remove('ctx-out');
      }
    }, 120);
  }
}
