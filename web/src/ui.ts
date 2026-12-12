import { emblem } from './emblem';
import { icon } from './icons';
import { sfx } from './sfx';
import { ambient } from './ambient';
import { ACHIEVEMENTS, isUnlocked } from './achievements';
import {
  AGE_COLORS,
  AGE_NAMES,
  BASE_PRICE,
  GROUPS,
  CHARACTERS,
  COINS,
  GOODS,
  KS,
  LEVELS,
  MAP,
  POLICIES,
  POLICY_COLORS,
  RELIGIONS,
  TREATIES,
  RES,
  TECHS,
  TOOLS,
  VS,
  kingdomName,
  state,
  views,
  villageName,
  year,
  type Selection,
  type ToolGroup,
} from './state';

export const SPEEDS = [1, 5, 25, 100];

export interface Actions {
  selectTool(id: string): void;
  nukeMode(launcher: number): void;
  targetMode(launcher: number, mode: 'nuke' | 'war' | 'peace'): void;
  setSpeed(s: number): void;
  togglePause(): void;
  setBrush(n: number): void;
  toggleTerritory(): void;
  toggleNames(): void;
  toggleResources(): void;
  toggleAtlas(): void;
  diplomacy(a: number, b: number, war: boolean): void;
  save(): void;
  load(): void;
  rename(kind: 'village' | 'kingdom', id: number, name: string): void;
  newWorld(size?: number, seed?: number): void;
  exportSave(): void;
  importSave(): void;
  select(sel: Selection | null): void;
  focus(x: number, y: number, zoom?: number): void;
  jump(x: number, y: number): void;
}

export interface Announcement {
  kind: 'war' | 'peace' | 'conquest' | 'fall' | 'weather' | 'nuke' | 'space';
  icon: string;
  title: string;
  html: string;
}

/** Tipos de suceso: icono, color y grupo del filtro del historial. */
export const CATS: Record<string, { icon: string; color: string; group: 'war' | 'realm' | 'world'; title: string; toast: boolean }> = {
  war: { icon: 'sword', color: '#ff6b5b', group: 'war', title: 'Guerra', toast: true },
  peace: { icon: 'sprout', color: '#7edc6c', group: 'war', title: 'Paz', toast: true },
  conquest: { icon: 'crown', color: '#ffa23d', group: 'war', title: 'Conquista', toast: true },
  leader: { icon: 'crown', color: '#e6c1ff', group: 'realm', title: 'Gobierno', toast: true },
  disaster: { icon: 'skull', color: '#ff8a6b', group: 'world', title: 'Suceso', toast: true },
  independence: { icon: 'crown', color: '#c77dff', group: 'war', title: 'Independencia', toast: true },
  fall: { icon: 'x', color: '#c9d0dc', group: 'war', title: 'Reino caído', toast: true },
  kingdom: { icon: 'crown', color: '#f6c343', group: 'realm', title: 'Nuevo reino', toast: true },
  age: { icon: 'gem', color: '#4fd8c6', group: 'realm', title: 'Nueva edad', toast: true },
  city: { icon: 'home', color: '#7fb8ff', group: 'realm', title: 'Nueva ciudad', toast: false },
  treaty: { icon: 'scroll', color: '#8ecbff', group: 'realm', title: 'Diplomacia', toast: true },
  conflict: { icon: 'sword', color: '#ff9d6b', group: 'war', title: 'Conflicto', toast: true },
  finance: { icon: 'chart', color: '#7fdcc2', group: 'world', title: 'Finanzas', toast: true },
  money: { icon: 'coin', color: '#ffd166', group: 'world', title: 'Moneda', toast: true },
  weather: { icon: 'sun', color: '#ffb347', group: 'world', title: 'Clima', toast: true },
  famine: { icon: 'users', color: '#ff8a6b', group: 'world', title: 'Hambruna', toast: false },
  village: { icon: 'home', color: '#a9b2c0', group: 'world', title: 'Aldea perdida', toast: false },
  tech: { icon: 'gem', color: '#7fe3d4', group: 'realm', title: 'Técnica', toast: true },
  culture: { icon: 'users', color: '#e6c1ff', group: 'realm', title: 'Cultura', toast: true },
  nuke: { icon: 'skull', color: '#b6f26b', group: 'war', title: 'Guerra nuclear', toast: true },
  council: { icon: 'scroll', color: '#8ecbff', group: 'realm', title: 'Consejo mundial', toast: true },
  energy: { icon: 'bolt', color: '#ffb347', group: 'world', title: 'Energía', toast: true },
  space: { icon: 'star', color: '#9ab8ff', group: 'world', title: 'Espacio', toast: true },
  society: { icon: 'users', color: '#ffb8d9', group: 'realm', title: 'Sociedad', toast: true },
  scenario: { icon: 'trophy', color: '#ffd166', group: 'world', title: 'Escenario', toast: true },
  climate: { icon: 'cloud', color: '#8ec5ff', group: 'world', title: 'Clima', toast: true },
};

/** Categorías que siempre salen como notificación; las demás solo si se activan todas. */
const MAJOR = new Set(['war', 'peace', 'conquest', 'independence', 'fall', 'kingdom', 'conflict', 'scenario', 'nuke', 'council']);

export interface Notice {
  cat: string;
  html: string;
  x: number;
  y: number;
  year: number;
  kingdoms: number[];
}

export interface ChronicleEntry {
  cat?: string;
  year: number;
  html: string;
  kingdom: number;
  x: number;
  y: number;
}

const fmt = (n: number) => Math.round(n).toLocaleString('es-ES');

function bar(label: string, value: number, max: number, tone: string): string {
  const pct = max > 0 ? Math.min(100, (value / max) * 100) : 0;
  return `<div class="bar"><div class="bar-top"><span>${label}</span><b>${fmt(value)} / ${fmt(max)}</b></div><div class="track"><i class="${tone}" style="width:${pct}%"></i></div></div>`;
}

function agePill(age: number): string {
  return `<span class="age" style="--c:${AGE_COLORS[age]}">Edad de ${AGE_NAMES[age]}</span>`;
}

function req(name: string, color: string, have: number, need: number, note = ''): string {
  const done = have >= need;
  const pct = need > 0 ? Math.min(100, (have / need) * 100) : 100;
  return `<div class="req${done ? ' done' : ''}"><span class="rn"><i class="sw" style="background:${color}"></i>${name}</span><span class="rv">${fmt(Math.min(have, need))} / ${fmt(need)}</span><div class="track"><i style="width:${pct}%;background:${color}"></i></div>${note ? `<small class="rnote">${note}</small>` : ''}</div>`;
}

export class UI {
  readonly minimap: HTMLCanvasElement;
  private readonly chronicle: ChronicleEntry[] = [];
  private chronicleDirty = true;
  private editing = false;
  private econKingdom: number | null = null;
  private econTab: 'sum' | 'macro' | 'fin' | 'trade' | 'world' = 'sum';
  private histFilter: 'all' | 'war' | 'realm' | 'world' | 'saga' = 'all';
  private sagaKey = '';
  private rankBy: 'power' | 'pop' | 'mil' = 'power';
  private atlasKingdom: number | null = null;
  private readonly el: Record<string, HTMLElement> = {};

  constructor(
    root: HTMLElement,
    private readonly act: Actions,
  ) {
    root.innerHTML = `
      <div id="topbar" class="panel">
        <div class="brand"><span class="logo">${icon('sun', 32)}</span>Numen</div>
        <div class="clock" id="year">Año 1</div>
        <div class="season" id="season"></div>
        <div class="season faith" id="faith" data-tip="Fe: crece con la población y se gasta en poderes">${icon('star', 16)}<b id="faith-v">0</b></div>
        <div class="seg" id="speeds">
          <button data-pause data-tip="Pausa (Espacio)"></button>
          ${SPEEDS.map((s) => `<button data-speed="${s}" data-tip="Velocidad x${s}">x${s}</button>`).join('')}
        </div>
      </div>

      <div id="actions" class="panel">
        <button data-act="atlas" data-tip="Atlas de reinos (L)" data-side="left">${icon('book')}<small>Atlas</small></button>
        <button data-act="chronicle" data-tip="Historial de sucesos (C)" data-side="left">${icon('scroll')}<small>Historial</small></button>
        <button data-act="economy" data-tip="Economía y monedas (E)" data-side="left">${icon('coin')}<small>Economía</small></button>
        <button data-act="gov" data-tip="Gobierno: gobierna un reino (clic derecho en un reino → Gobernar)" data-side="left">${icon('crown')}<small>Gobierno</small></button>
        <button data-act="military" data-tip="Militar: guerras y ejércitos (G)" data-side="left">${icon('sword')}<small>Militar</small></button>
        <button data-act="diplomacy" data-tip="Diplomacia: tratados, pactos y leyes de guerra" data-side="left">${icon('target')}<small>Diplomacia</small></button>
        <button data-act="world" data-tip="Mundo: espacio, exploración y personajes" data-side="left">${icon('map')}<small>Mundo</small></button>
        <button data-act="insight" data-tip="Estadísticas y logros" data-side="left">${icon('chart')}<small>Datos</small></button>
        <button data-act="ranking" data-tip="Ranking de reinos (K)" data-side="left">${icon('trophy')}<small>Ranking</small></button>
        <button data-act="menu" data-tip="Guardar, cargar y opciones" data-side="left">${icon('menu')}<small>Menú</small></button>
      </div>

      <div id="menu" class="panel" hidden>
        <button class="mitem" data-act="save">${icon('save')}<span>Guardar partida</span><kbd>Ctrl+S</kbd></button>
        <button class="mitem" data-act="load">${icon('folder')}<span>Cargar partida</span></button>
        <button class="mitem" data-act="newworld:512">${icon('refresh')}<span>Nuevo mundo pequeño</span><kbd>512</kbd></button>
        <button class="mitem" data-act="newworld:1024">${icon('refresh')}<span>Nuevo mundo grande</span><kbd>1024</kbd></button>
        <button class="mitem" data-act="newworld:2048">${icon('refresh')}<span>Nuevo mundo enorme</span><kbd>2048</kbd></button>
        <div class="msep"></div>
        <button class="mitem" data-act="territory">${icon('layers')}<span>Territorios</span><kbd>T</kbd></button>
        <button class="mitem" data-act="names">${icon('tag')}<span>Nombres</span><kbd>N</kbd></button>
        <button class="mitem" data-act="resources">${icon('gem')}<span>Recursos y menas</span><kbd>R</kbd></button>
        <button class="mitem" data-act="economy">${icon('coin')}<span>Economía y monedas</span><kbd>E</kbd></button>
        <button class="mitem" data-act="ranking">${icon('trophy')}<span>Ranking de reinos</span><kbd>K</kbd></button>
        <button class="mitem" data-act="chronicle">${icon('scroll')}<span>Historial</span><kbd>C</kbd></button>
        <button class="mitem" data-act="allnotices">${icon('scroll')}<span>Todas las notificaciones</span></button>
        <button class="mitem" data-act="bigalerts">${icon('sword')}<span>Avisos a pantalla completa</span></button>
        <button class="mitem" data-act="minimap">${icon('map')}<span>Minimapa</span><kbd>M</kbd></button>
        <button class="mitem" data-act="music">${icon('bolt')}<span>Música y ambiente</span></button>
        <button class="mitem" data-act="seed">${icon('refresh')}<span>Semilla del mundo…</span></button>
        <button class="mitem" data-act="tutorial">${icon('book')}<span>Ver el tutorial otra vez</span></button>
        <button class="mitem" data-act="spectator">${icon('eye')}<span>Modo espectador</span><kbd>V</kbd></button>
        <button class="mitem" data-act="nofog">${icon('layers')}<span>Quitar niebla de guerra</span></button>
        <button class="mitem" data-act="export">${icon('save')}<span>Exportar partida a un archivo</span></button>
        <button class="mitem" data-act="import">${icon('folder')}<span>Importar partida desde un archivo</span></button>
        <button class="mitem" data-act="warmap">${icon('sword')}<span>Estrategias militares en el mapa</span></button>
        <button class="mitem" data-act="sound">${icon('bolt')}<span>Sonidos de interfaz</span></button>
      </div>

      <section class="panel" id="stats">
        <span class="stat" data-tip="Población"><span class="ico">${icon('users', 16)}</span><b id="s-pop">0</b></span>
        <span class="stat" data-tip="Poblados"><span class="ico">${icon('home', 16)}</span><b id="s-vil">0</b></span>
        <span class="stat" data-tip="Ciudades"><span class="ico">${icon('target', 16)}</span><b id="s-city">0</b></span>
        <span class="stat" data-tip="Reinos"><span class="ico">${icon('crown', 16)}</span><b id="s-king">0</b></span>
      </section>

      <section id="ranking" class="panel" hidden>
        <h3>${icon('trophy', 16)}Ranking de reinos
          <button class="x rclose" data-act="ranking" data-tip="Cerrar (K)">${icon('x', 14)}</button></h3>
        <div class="tabs" id="rank-tabs">
          <button data-rank="power" class="active">Fuerza</button>
          <button data-rank="pop">Población</button>
          <button data-rank="mil">Militar</button>
        </div>
        <div id="ranking-list" class="list"></div>
      </section>

      <div id="economy" class="panel" hidden>
        <aside><h3>${icon('coin', 16)}Economía</h3><div id="econ-kingdoms" class="list"></div></aside>
        <section><div id="econ-detail" class="econ-detail"></div></section>
        <button class="x close" data-act="economy" data-tip="Cerrar (E)" data-side="left">${icon('x', 14)}</button>
      </div>

      <div id="atlas" class="panel" hidden>
        <aside><h3>${icon('book', 16)}Atlas</h3><div id="atlas-kingdoms" class="list"></div></aside>
        <section><div id="atlas-detail" class="list"></div></section>
        <button class="x close" data-act="atlas" data-tip="Cerrar (Esc)" data-side="left">${icon('x', 14)}</button>
      </div>

      <div id="military" class="panel win" hidden>
        <header class="whead">${icon('sword', 18)}<b>Militar</b><span id="military-sub"></span>
          <button class="x close" data-act="military" data-tip="Cerrar (G)" data-side="left">${icon('x', 14)}</button></header>
        <div id="military-body" class="wbody"></div>
      </div>
      <div id="insight" class="panel win" hidden>
        <header class="whead">${icon('chart', 18)}<b>Estadísticas y logros</b><span id="insight-sub"></span>
          <button class="x close" data-act="insight" data-tip="Cerrar" data-side="left">${icon('x', 14)}</button></header>
        <div id="insight-body" class="wbody"></div>
      </div>
      <div id="gov" class="panel win" hidden>
        <header class="whead">${icon('crown', 18)}<b>Gobierno</b><span id="gov-sub"></span>
          <button class="x close" data-act="gov" data-tip="Cerrar" data-side="left">${icon('x', 14)}</button></header>
        <div id="gov-body" class="wbody"></div>
      </div>
      <div id="diplomacy" class="panel win" hidden>
        <header class="whead">${icon('target', 18)}<b>Diplomacia</b><span id="diplomacy-sub"></span>
          <button class="x close" data-act="diplomacy" data-tip="Cerrar" data-side="left">${icon('x', 14)}</button></header>
        <div id="diplomacy-body" class="wbody"></div>
      </div>
      <div id="world" class="panel win" hidden>
        <header class="whead">${icon('map', 18)}<b>Mundo</b><span id="world-sub"></span>
          <button class="x close" data-act="world" data-tip="Cerrar" data-side="left">${icon('x', 14)}</button></header>
        <div class="chips wtabs" id="world-tabs">
          <button class="chipbtn on" data-wtab="space">Hitos</button><button class="chipbtn" data-wtab="expl">Exploración</button><button class="chipbtn" data-wtab="fig">Personajes</button><button class="chipbtn" data-wtab="quest">Misiones</button>
        </div>
        <div id="world-body" class="wbody"></div>
      </div>
      <div id="nukebar" hidden></div>
      <div id="targetbar" hidden></div>
      <div id="fogbar" hidden></div>
      <div id="announce"></div>
      <div id="notices"></div>
      <div id="toasts"></div>
      <div id="modal" class="modal" hidden>
        <div class="panel box">
          <p id="modal-text"></p>
          <div class="row">
            <button class="mbtn" data-modal="no">Cancelar</button>
            <button class="mbtn primary" data-modal="yes">Aceptar</button>
          </div>
        </div>
      </div>

      <div id="minimap-wrap" class="panel"><canvas id="minimap"></canvas></div>

      <div id="right">
        <section class="panel" id="inspector" hidden></section>
        <section class="panel grow" id="chronicle" hidden>
          <h3>${icon('scroll', 16)}Historial
            <button class="x rclose" data-act="replay" data-tip="Repetición: recorre los sucesos en orden">${icon('play', 14)}</button>
            <button class="x rclose" data-act="chronicle" data-tip="Cerrar (C)">${icon('x', 14)}</button></h3>
          <div class="tabs" id="hist-tabs">
            <button data-hist="all" class="active">Todo</button>
            <button data-hist="war">Guerra</button>
            <button data-hist="realm">Reinos</button>
            <button data-hist="world">Mundo</button>
            <button data-hist="saga">Crónica</button>
          </div>
          <div id="chronicle-list" class="list"></div>
        </section>
      </div>

      <div id="bottom">
        <div id="brushbar" class="panel" hidden>
          <label for="brush">Pincel</label>
          <input id="brush" type="range" min="1" max="24" value="${state.brush}" />
          <b id="brush-val">${state.brush}</b>
        </div>
        <div id="flyout" class="panel" hidden></div>
        <div id="toolbar" class="panel">
          ${GROUPS.map((g, i) => `<button class="tool cat" data-cat="${g.id}" data-tip="${g.tip}">
              <span class="tool-ic" style="color:${g.color}">${icon(g.icon, 28)}</span>
              <span class="tool-name">${g.label}</span>
              <kbd>${i === 0 ? 'Tab' : ''}</kbd>
            </button>`).join('')}
        </div>
      </div>`;

    this.minimap = root.querySelector('#minimap') as HTMLCanvasElement;
    for (const id of ['season', 'faith-v', 'economy', 'econ-kingdoms', 'econ-detail', 'announce', 'notices', 'hist-tabs', 'toasts', 'modal', 'modal-text', 'atlas', 'atlas-kingdoms', 'atlas-detail', 'year', 'speeds', 'actions', 'stats', 'ranking', 'ranking-list', 'rank-tabs', 'menu', 'minimap-wrap', 'chronicle', 'inspector', 'chronicle-list', 'toolbar', 'flyout', 'insight', 'insight-body', 'insight-sub', 'gov', 'gov-body', 'gov-sub', 'military', 'military-body', 'military-sub', 'diplomacy', 'diplomacy-body', 'diplomacy-sub', 'world', 'world-body', 'world-sub', 'world-tabs', 'nukebar', 'targetbar', 'fogbar', 'brushbar', 'brush', 'brush-val', 's-pop', 's-vil', 's-city', 's-king']) {
      this.el[id] = root.querySelector('#' + id) as HTMLElement;
    }

    this.sizeMinimap();
    // Los paneles de datos se repintan cada pocas décimas. Para que los botones conserven su animación al pasar el
    // ratón o al pulsarlos, un repintado se omite si el contenido es idéntico o si el ratón está sobre un botón.
    const innerDesc = Object.getOwnPropertyDescriptor(Element.prototype, 'innerHTML')!;
    for (const id of ['world-body', 'military-body', 'diplomacy-body', 'gov-body', 'econ-detail', 'econ-kingdoms', 'atlas-detail', 'atlas-kingdoms', 'ranking-list', 'chronicle-list', 'inspector']) {
      const el = this.el[id];
      Object.defineProperty(el, 'innerHTML', {
        configurable: true,
        get: () => innerDesc.get!.call(el) as string,
        set: (v: string) => {
          if (el.dataset.h === v) return;
          if (performance.now() > this.forceRenderUntil && el.querySelector('button:hover, button:active, a:hover')) return;
          el.dataset.h = v;
          innerDesc.set!.call(el, v);
        },
      });
    }
    addEventListener('resize', () => this.sizeMinimap());
    this.bind(root);
    this.sync();
  }

  private sizeMinimap() {
    const size = Math.round(this.minimap.parentElement!.clientWidth - 24);
    this.minimap.width = Math.round(size * devicePixelRatio);
    this.minimap.height = this.minimap.width;
    this.minimap.style.width = `${size}px`;
    this.minimap.style.height = `${size}px`;
  }

  private lastPointerUp = 0;

  private bind(root: HTMLElement) {
    // Tooltips en una capa propia por encima de todo: los de CSS quedaban tapados por otros paneles.
    const tip = document.createElement('div');
    tip.id = 'tip';
    tip.hidden = true;
    document.body.append(tip);
    let tipTimer = 0;
    let tipFor: HTMLElement | null = null;
    const hideTip = () => {
      clearTimeout(tipTimer);
      tipFor = null;
      tip.classList.remove('on');
      tip.hidden = true;
    };
    root.addEventListener('pointerover', (e) => {
      const el = (e.target as HTMLElement).closest<HTMLElement>('[data-tip]');
      if (el === tipFor) return;
      hideTip();
      if (!el || !el.dataset.tip) return;
      tipFor = el;
      tipTimer = window.setTimeout(() => {
        if (!el.isConnected) return;
        tip.textContent = el.dataset.tip ?? '';
        tip.hidden = false;
        const r = el.getBoundingClientRect();
        const w = tip.offsetWidth;
        const h = tip.offsetHeight;
        const below = r.top < innerHeight / 2;
        const left = Math.max(8, Math.min(r.left + r.width / 2 - w / 2, innerWidth - w - 8));
        const top = below ? r.bottom + 10 : r.top - h - 10;
        tip.style.left = `${left}px`;
        tip.style.top = `${Math.max(8, Math.min(top, innerHeight - h - 8))}px`;
        tip.classList.remove('on');
        void tip.offsetWidth;
        tip.classList.add('on');
      }, 260);
    });
    root.addEventListener('pointerout', (e) => {
      const to = (e as PointerEvent).relatedTarget as HTMLElement | null;
      if (tipFor && !(to && tipFor.contains(to))) hideTip();
    });
    root.addEventListener('pointerdown', hideTip);
    addEventListener('wheel', hideTip, { passive: true });

    // Sonidos y rebote de los botones: pasar por encima, pulsar.
    let lastBtn: Element | null = null;
    root.addEventListener('pointerover', (e) => {
      const b = (e.target as HTMLElement).closest('button');
      if (b && b !== lastBtn) sfx.hover();
      lastBtn = b;
    });
    root.addEventListener('pointerdown', (e) => {
      if ((e.target as HTMLElement).closest('button')) sfx.click();
    });
    // Los paneles se repintan cada pocos décimas: si el DOM cambia entre pulsar y soltar, `click` se pierde.
    // Por eso el ratón actúa al soltar (pointerup) y `click` solo atiende al teclado.
    const handle = (e: Event) => {
      this.forceRenderUntil = performance.now() + 450;
      if ((e.target as HTMLElement).tagName === 'INPUT') return;
      if (!this.el.menu.hidden && !(e.target as HTMLElement).closest('#menu,[data-act="menu"]')) this.toggleMenu();
      const t = (e.target as HTMLElement).closest<HTMLElement>('[data-econ-k],[data-econ-tab],[data-hist],[data-scn],[data-notice],[data-rank],[data-war],[data-peace],[data-rename],[data-atlas-k],[data-tool],[data-cat],[data-nuke],[data-fog],[data-gov],[data-wtab],[data-wbody],[data-govern],[data-dip-all],[data-speed],[data-pause],[data-act],[data-kingdom],[data-village],[data-chron],[data-close],[data-goto]');
      if (!t) return;
      const d = t.dataset;
      if (d.econK !== undefined) {
        this.econKingdom = Number(d.econK);
        this.renderEconomy();
      } else if (d.econTab) {
        this.econTab = d.econTab as typeof this.econTab;
        this.renderEconomy();
      } else if (d.wtab) {
        this.worldTab = d.wtab as typeof this.worldTab;
        this.el['world-tabs'].querySelectorAll('button').forEach((b) => b.classList.toggle('on', b.dataset.wtab === this.worldTab));
        this.renderWorld();
      } else if (d.wbody !== undefined) {
        const [bx, by] = d.wbody.split(',').map(Number);
        this.act.focus(bx, by, 3 * devicePixelRatio);
      } else if (d.hist) {
        this.histFilter = d.hist as typeof this.histFilter;
        this.sagaKey = '';
        this.el['hist-tabs'].querySelectorAll('button').forEach((b) => b.classList.toggle('active', b.dataset.hist === this.histFilter));
        this.chronicleDirty = true;
        this.refresh();
      } else if (d.scn !== undefined) {
        state.world.set_scenario(Number(d.scn));
        this.sagaKey = '';
        this.refresh();
      } else if (d.notice !== undefined) {
        const [x, y] = d.notice.split(',').map(Number);
        this.act.focus(x, y, 10 * devicePixelRatio);
        t.remove();
      } else if (d.rank) {
        this.rankBy = d.rank as 'power' | 'pop' | 'mil';
        this.el['rank-tabs'].querySelectorAll('button').forEach((b) => b.classList.toggle('active', b.dataset.rank === this.rankBy));
        this.renderRanking();
      } else if (d.war) {
        const [a, b] = d.war.split(':').map(Number);
        this.act.diplomacy(a, b, true);
      } else if (d.peace) {
        const [a, b] = d.peace.split(':').map(Number);
        this.act.diplomacy(a, b, false);
      } else if (d.rename) this.startRename(t);
      else if (d.atlasK !== undefined) {
        this.atlasKingdom = Number(d.atlasK);
        this.renderAtlas(true);
      } else if (d.govern !== undefined) {
        state.world.set_player(Number(d.govern));
        this.toast(`Ahora gobiernas ${kingdomName(Number(d.govern))}`);
        this.openGov();
      } else if (d.gov !== undefined) {
        this.govAction(d.gov);
      } else if (d.fog !== undefined) {
        state.fogAs = Number(d.fog);
        this.refresh();
      } else if (d.dipAll !== undefined) {
        this.dipFocus = null;
        this.renderDiplomacy();
      } else if (d.nuke !== undefined) this.act.nukeMode(Number(d.nuke));
      else if (d.cat) this.setCat(d.cat as ToolGroup);
      else if (d.tool) this.act.selectTool(d.tool);
      else if (d.speed) this.act.setSpeed(Number(d.speed));
      else if (d.pause !== undefined) this.act.togglePause();
      else if (d.act) this.onAction(d.act);
      else if (d.kingdom !== undefined) {
        const id = Number(d.kingdom);
        this.act.select({ kind: 'kingdom', id });
        this.focusKingdom(id);
      } else if (d.village !== undefined) {
        const id = Number(d.village);
        this.act.select({ kind: 'village', id });
        const info = state.world.village_info(id);
        if (info.length) this.act.focus(info[0], info[1], 12 * devicePixelRatio);
      } else if (d.chron !== undefined) {
        const c = this.chronicle[Number(d.chron)];
        if (c) this.act.focus(c.x, c.y, 8 * devicePixelRatio);
      } else if (d.goto !== undefined) {
        const [x, y] = d.goto.split(',').map(Number);
        this.act.focus(x, y, 10 * devicePixelRatio);
      } else if (d.close !== undefined) this.act.select(null);
    };
    root.addEventListener('pointerup', (e) => {
      if (e.button !== 0) return;
      this.lastPointerUp = performance.now();
      handle(e);
    });
    root.addEventListener('click', (e) => {
      if (performance.now() - this.lastPointerUp < 600 && (e as MouseEvent).detail > 0) return;
      handle(e);
    });

    (this.el.brush as HTMLInputElement).addEventListener('input', (e) => {
      this.act.setBrush(Number((e.target as HTMLInputElement).value));
    });

    const mm = this.minimap;
    const move = (e: PointerEvent) => {
      const r = mm.getBoundingClientRect();
      this.act.jump(((e.clientX - r.left) / r.width) * MAP, ((e.clientY - r.top) / r.height) * MAP);
    };
    mm.addEventListener('pointerdown', (e) => {
      mm.setPointerCapture(e.pointerId);
      move(e);
    });
    mm.addEventListener('pointermove', (e) => {
      if (mm.hasPointerCapture(e.pointerId)) move(e);
    });
  }

  private onAction(a: string) {
    if (a === 'territory') this.act.toggleTerritory();
    else if (a === 'names') this.act.toggleNames();
    else if (a === 'resources') this.act.toggleResources();
    else if (a === 'atlas') this.act.toggleAtlas();
    else if (a === 'save') this.act.save();
    else if (a === 'load') this.act.load();
    else if (a.startsWith('newworld')) this.act.newWorld(Number(a.split(':')[1]) || undefined);
    else if (a === 'menu') {
      this.toggleMenu();
      return;
    } else if (a === 'allnotices') {
      state.allNotices = !state.allNotices;
      try {
        localStorage.setItem('numen.allNotices', state.allNotices ? '1' : '0');
      } catch {
        // sin almacenamiento: la opción vale solo para esta sesión
      }
      this.sync();
    } else if (a === 'bigalerts') {
      state.bigAlerts = !state.bigAlerts;
      try {
        localStorage.setItem('numen.bigAlerts', state.bigAlerts ? '1' : '0');
      } catch {
        // sin almacenamiento: la opción vale solo para esta sesión
      }
      this.sync();
    } else if (a === 'gov') this.toggleGov();
    else if (a === 'military') this.toggleMilitary();
    else if (a === 'world') this.toggleWorld();
    else if (a === 'diplomacy') this.toggleDiplomacy();
    else if (a === 'insight') this.toggleInsight();
    else if (a === 'music') {
      ambient.set(!ambient.enabled);
      this.sync();
    } else if (a === 'seed') {
      const cur = state.world.world_seed();
      void navigator.clipboard?.writeText(String(cur)).catch(() => undefined);
      const raw = window.prompt(`Semilla de este mundo: ${cur} (copiada).\nEscribe otra semilla para crear un mundo nuevo con ella, o cancela:`, String(cur));
      const n = raw === null || raw.trim() === '' ? NaN : Number(raw);
      if (Number.isFinite(n) && n >= 0) this.act.newWorld(undefined, Math.floor(n) >>> 0);
    } else if (a === 'tutorial') window.dispatchEvent(new Event('numen:tutorial'));
    else if (a === 'spectator') {
      state.spectator = !state.spectator;
      this.toast(state.spectator ? 'Modo espectador: la cámara seguirá los grandes sucesos' : 'Modo espectador desactivado');
      this.sync();
    } else if (a === 'nofog') {
      state.fogAs = null;
      this.refresh();
    } else if (a === 'export') this.act.exportSave();
    else if (a === 'import') this.act.importSave();
    else if (a === 'replay') this.toggleReplay();
    else if (a === 'warmap') {
      state.showWar = !state.showWar;
      this.sync();
    } else if (a === 'sound') {
      sfx.set(!sfx.enabled);
      this.sync();
    } else if (a === 'economy') this.toggleEconomy();
    else if (a === 'ranking') this.toggleRanking();
    else if (a === 'chronicle') this.toggleChronicle();
    else if (a === 'minimap') this.toggleMinimap();
    if (a === 'save' || a === 'load' || a.startsWith('newworld')) this.setOpen(this.el.menu, false);
  }

  private focusKingdom(id: number) {
    const info = state.world.kingdom_info(id);
    if (!info.length || info[3] < 0) return;
    const v = state.world.village_info(info[3]);
    if (v.length) this.act.focus(v[0], v[1], 4 * devicePixelRatio);
  }

  pushChronicle(e: ChronicleEntry) {
    this.chronicle.unshift(e);
    if (this.chronicle.length > 500) this.chronicle.pop();
    this.chronicleDirty = true;
  }

  clearChronicle() {
    this.chronicle.length = 0;
    this.chronicleDirty = true;
  }

  private annQueue: Announcement[] = [];
  private annBusy = false;

  /** Etiqueta de reino con su color, para componer avisos. */
  kingdomTag(id: number): string {
    return `<span class="ktag">${emblem(id, 2)}<b>${kingdomName(id)}</b></span>`;
  }

  /** Notificación abajo a la derecha: tipo, escudos de los reinos implicados y clic para ir al sitio. */
  notify(n: Notice) {
    const cat = CATS[n.cat] ?? CATS.kingdom;
    if (!cat.toast) return;
    // Solo lo importante sale como notificación; lo demás queda en el historial.
    if (!state.allNotices && !MAJOR.has(n.cat)) return;
    sfx.notice();
    const now = performance.now();
    // Mismo tipo de aviso seguido: se funde en una tarjeta con contador.
    const prev = this.lastNotice;
    if (prev && prev.cat === n.cat && n.cat !== 'conquest' && now - prev.t < 8000 && prev.el.isConnected) {
      prev.count++;
      prev.t = now;
      prev.el.querySelector('.ntxt')!.innerHTML = `<b>${prev.count} avisos</b> · ${n.html}`;
      prev.el.querySelector('small')!.textContent = `Año ${n.year}`;
      prev.el.classList.remove('out');
      clearTimeout(prev.t1);
      clearTimeout(prev.t2);
      prev.t1 = window.setTimeout(() => prev.el.classList.add('out'), 7000);
      prev.t2 = window.setTimeout(() => prev.el.remove(), 7500);
      return;
    }
    // Límite global: como mucho 3 tarjetas por cada 4 segundos; el resto va solo al historial.
    this.recent = this.recent.filter((t) => now - t < 4000);
    if (this.recent.length >= 3) return;
    this.recent.push(now);
    // Varias conquistas seguidas del mismo reino se funden en una sola tarjeta.
    if (n.cat === 'conquest' && this.lastConquest && this.lastConquest.k === n.kingdoms[0] && now - this.lastConquest.t < 5000 && this.lastConquest.el.isConnected) {
      const lc = this.lastConquest;
      lc.count++;
      lc.t = now;
      lc.el.querySelector('.ntxt')!.innerHTML = `<b>${kingdomName(lc.k)}</b> conquista <b>${lc.count} poblados</b>`;
      lc.el.querySelector('small')!.textContent = `Año ${n.year}`;
      lc.el.classList.remove('out');
      clearTimeout(lc.t1);
      clearTimeout(lc.t2);
      lc.t1 = window.setTimeout(() => lc.el.classList.add('out'), 7000);
      lc.t2 = window.setTimeout(() => lc.el.remove(), 7500);
      return;
    }
    const el = document.createElement('button');
    el.className = 'notice';
    el.style.setProperty('--nc', cat.color);
    el.dataset.notice = `${n.x},${n.y}`;
    el.innerHTML = `
      <span class="nic">${icon(cat.icon, 16)}</span>
      <span class="nbody">
        <span class="nhead"><b>${cat.title}</b>${n.kingdoms.map((k) => emblem(k, 1)).join('')}<small>Año ${n.year}</small></span>
        <span class="ntxt">${n.html}</span>
      </span>`;
    const box = this.el.notices;
    box.append(el);
    while (box.children.length > 3) box.firstElementChild?.remove();
    const t1 = window.setTimeout(() => el.classList.add('out'), 7000);
    const t2 = window.setTimeout(() => el.remove(), 7500);
    if (n.cat === 'conquest') this.lastConquest = { el, k: n.kingdoms[0], count: 1, t: now, t1, t2 };
    this.lastNotice = { el, cat: n.cat, count: 1, t: now, t1, t2 };
  }

  private lastNotice: { el: HTMLElement; cat: string; count: number; t: number; t1: number; t2: number } | null = null;
  private recent: number[] = [];

  private lastConquest: { el: HTMLElement; k: number; count: number; t: number; t1: number; t2: number } | null = null;

  /** Aviso a pantalla completa: destello de color y una cinta ancha con título enorme. Se encolan. */
  announce(a: Announcement) {
    if (this.annQueue.length >= 3) return;
    this.annQueue.push(a);
    this.nextAnnouncement();
  }

  private nextAnnouncement() {
    if (this.annBusy) return;
    const a = this.annQueue.shift();
    if (!a) return;
    this.annBusy = true;
    const el = document.createElement('div');
    el.className = `banner ${a.kind}`;
    el.innerHTML = `
      <div class="flash"></div>
      <div class="band">
        <span class="bicon">${icon(a.icon, 32)}</span>
        <div class="btext"><b class="btitle">${a.title}</b><div class="bsub">${a.html}</div></div>
        <span class="bicon">${icon(a.icon, 32)}</span>
      </div>`;
    this.el.announce.append(el);
    setTimeout(() => el.classList.add('out'), 4200);
    setTimeout(() => {
      el.remove();
      this.annBusy = false;
      this.nextAnnouncement();
    }, 4800);
  }

  toast(text: string, tone: 'ok' | 'warn' = 'ok') {
    const t = document.createElement('div');
    t.className = `toast ${tone}`;
    t.textContent = text;
    this.el.toasts.append(t);
    if (tone === 'warn') sfx.error();
    setTimeout(() => t.classList.add('out'), 2600);
    setTimeout(() => t.remove(), 3100);
  }

  /** Ventana de confirmación con el estilo del juego. */
  confirm(text: string): Promise<boolean> {
    return new Promise((resolve) => {
      this.el['modal-text'].textContent = text;
      this.el.modal.hidden = false;
      sfx.open();
      const handler = (e: Event) => {
        const t = (e.target as HTMLElement).closest<HTMLElement>('[data-modal]');
        if (!t) return;
        this.el.modal.hidden = true;
        this.el.modal.removeEventListener('click', handler);
        resolve(t.dataset.modal === 'yes');
      };
      this.el.modal.addEventListener('click', handler);
    });
  }

  chronicleData(): ChronicleEntry[] {
    return this.chronicle.map((c) => ({ ...c }));
  }

  setChronicle(list: ChronicleEntry[]) {
    this.chronicle.length = 0;
    this.chronicle.push(...list);
    this.chronicleDirty = true;
  }

  /** Abre o cierra un panel con animación: al cerrar espera a que termine la salida antes de ocultarlo. */
  private setOpen(el: HTMLElement, open: boolean) {
    const closing = el.classList.contains('closing');
    if (open) {
      if (!el.hidden && !closing) return;
      el.hidden = false;
      el.classList.remove('closing');
      el.classList.remove('opening');
      void el.offsetWidth;
      el.classList.add('opening');
      sfx.open();
    } else {
      if (el.hidden || closing) return;
      el.classList.remove('opening');
      el.classList.add('closing');
      sfx.close();
      const done = () => {
        if (!el.classList.contains('closing')) return;
        el.hidden = true;
        el.classList.remove('closing');
      };
      el.addEventListener('animationend', done, { once: true });
      setTimeout(done, 320);
    }
  }

  /** Cambia un contador y lo hace rebotar si el valor es otro. */
  private bump(el: HTMLElement, text: string) {
    if (el.textContent === text) return;
    const first = el.textContent === '0' || el.textContent === '';
    el.textContent = text;
    if (first) return;
    el.classList.remove('bump');
    void el.offsetWidth;
    el.classList.add('bump');
  }

  private isOpen(el: HTMLElement) {
    return !el.hidden && !el.classList.contains('closing');
  }

  toggleMenu() {
    this.setOpen(this.el.menu, !this.isOpen(this.el.menu));
    this.el.actions.querySelector('[data-act="menu"]')!.classList.toggle('active', this.isOpen(this.el.menu));
  }

  toggleEconomy() {
    this.setOpen(this.el.economy, !this.isOpen(this.el.economy));
    this.sync();
    if (this.isOpen(this.el.economy)) this.renderEconomy();
  }

  /** Observatorio de solo lectura: cada gobierno decide su política; aquí solo se mira. */
  private renderEconomy() {
    if (this.el.economy.hidden) return;
    const k = views.kingdoms();
    const rows: { id: number; v: number; trend: number }[] = [];
    for (let i = 0; i < k.length; i += KS) {
      if (k[i] !== 1) continue;
      const id = i / KS;
      const m = state.world.kingdom_money(id);
      if (!m.length) continue;
      const hist = state.world.kingdom_money_hist(id);
      const back = hist[Math.max(0, hist.length - 10)] ?? m[0];
      rows.push({ id, v: m[0], trend: m[0] - back });
    }
    rows.sort((a, b) => b.v - a.v);
    if (this.econKingdom === null || !rows.some((r) => r.id === this.econKingdom)) this.econKingdom = rows[0]?.id ?? null;
    const coinName = (id: number) => `${COINS[state.world.kingdom_money(id)[7] ?? 0]} de ${kingdomName(id)}`;
    this.el['econ-kingdoms'].innerHTML = rows.length
      ? rows
          .map(
            (r) => `<div class="arow${r.id === this.econKingdom ? ' selected' : ''}" data-econ-k="${r.id}">
              ${emblem(r.id, 1)}
              <span class="grow-txt"><span class="nm">${COINS[state.world.kingdom_money(r.id)[7] ?? 0]}</span><small class="coinof">${kingdomName(r.id)}</small></span>
              <span class="num">${r.v.toFixed(2)}<small style="color:${r.trend > 0.02 ? '#7edc6c' : r.trend < -0.02 ? '#ff8a7a' : 'var(--muted)'}">${r.trend > 0.02 ? 'sube' : r.trend < -0.02 ? 'baja' : 'estable'}</small></span>
            </div>`,
          )
          .join('')
      : '<div class="empty">Aún no hay reinos con moneda.</div>';
    const sel = this.econKingdom;
    if (sel === null) {
      this.el['econ-detail'].innerHTML = '<div class="empty">Funda un reino para ver su economía.</div>';
      return;
    }
    const m = Array.from(state.world.kingdom_money(sel));
    const [val, money, backing, treasury, tax, policy, character, , exports, imports] = m;
    const reserve = Array.from(state.world.kingdom_reserve(sel));
    const others = rows.filter((r) => r.id !== sel).slice(0, 5);
    const fin = Array.from(state.world.kingdom_fin(sel));
    const tabs: [typeof this.econTab, string][] = [['sum', 'Resumen'], ['macro', 'Macroeconomía'], ['fin', 'Finanzas'], ['trade', 'Mercado'], ['world', 'Mundo']];
    const tabBar = `<div class="tabs econ-tabs">${tabs.map(([k2, l]) => `<button data-econ-tab="${k2}" class="${k2 === this.econTab ? 'active' : ''}">${l}</button>`).join('')}</div>`;
    const bodyHtml =
      this.econTab === 'macro' ? this.econMacro(sel, fin) : this.econTab === 'fin' ? this.econFinance(sel, fin, m) : this.econTab === 'trade' ? this.econMarket(sel, fin, m) : this.econTab === 'world' ? this.econWorld(rows) : `      <div class="econ-body">
        <div class="econ-top">
          <div class="bigv"><b>${val.toFixed(2)}</b><small>valor de la moneda (1,00 = a la par)</small>${(() => {
            const h = Array.from(state.world.kingdom_money_hist(sel));
            if (h.length < 4) return '';
            const old = h[Math.max(0, h.length - 10)];
            const infl = (old / h[h.length - 1] - 1) * 100;
            return `<small style="color:${infl > 8 ? '#ff9d8a' : infl < -8 ? '#8ee08a' : 'var(--muted)'}">Inflación reciente: ${infl > 0 ? '+' : ''}${infl.toFixed(0)} %</small>`;
          })()}</div>
          <canvas id="econ-chart" width="440" height="120"></canvas>
        </div>
        <div class="econ-grid">
          <div class="kv"><span>Dinero en circulación</span><b>${fmt(money)}</b></div>
          <div class="kv"><span>Respaldo en reservas</span><b>${fmt(backing)}</b></div>
          <div class="kv"><span>Tesoro</span><b>${fmt(treasury)}</b></div>
          <div class="kv"><span>Impuesto</span><b>${Math.round(tax * 100)} %</b></div>
          <div class="kv"><span>Exporta</span><b>${fmt(exports)}</b></div>
          <div class="kv"><span>Importa</span><b>${fmt(imports)}</b></div>
        </div>
        ${(() => {
          const un = Array.from(state.world.kingdom_unrest(sel));
          return un[1] === 1 || (un[2] ?? 0) > 0
            ? `<div class="chips">${un[1] === 1 ? '<span class="chip" style="color:#ff9d8a">En bancarrota</span>' : ''}${(un[2] ?? 0) > 0 ? `<span class="chip">Bancarrotas<b>${fmt(un[2])}</b></span>` : ''}</div>`
            : '';
        })()}
        <div class="sec">Reservas que respaldan la moneda</div>
        <div class="chips">${[2, 3, 4, 5].map((g) => `<span class="chip">${GOODS[g]}<b>${fmt(reserve[g] ?? 0)}</b></span>`).join('')}</div>
        ${
          others.length
            ? `<div class="sec">Tipos de cambio</div><div class="chips">${others
                .map((o) => `<span class="chip">1 ${COINS[state.world.kingdom_money(sel)[7]]} = <b>${(val / o.v).toFixed(2)}</b> ${COINS[state.world.kingdom_money(o.id)[7]]} ${kingdomName(o.id)}</span>`)
                .join('')}</div>`
            : ''
        }
        ${(() => {
          const tr = Array.from(state.world.kingdom_treaties(sel));
          const db = Array.from(state.world.kingdom_debts(sel));
          const rows: string[] = [];
          for (let i = 0; i < tr.length; i += 4) {
            const kind = tr[i];
            const other = tr[i + 1];
            const mine = tr[i + 2] === 1;
            const label = kind === 3 ? (mine ? 'Embargo a' : 'Embargo de') : kind === 4 ? (mine ? 'Aranceles a' : 'Aranceles de') : TREATIES[kind];
            const bad = kind >= 3;
            rows.push(`<span class="chip" style="${bad ? 'color:#ff9d8a' : 'color:#8ee08a'}">${label}<b>${emblem(other, 1)}${kingdomName(other)}</b></span>`);
          }
          for (let i = 0; i < db.length; i += 3) {
            rows.push(`<span class="chip" style="color:#c77dff">${db[i] === 1 ? 'Debe a' : 'Le debe'}<b>${emblem(db[i + 1], 1)}${kingdomName(db[i + 1])} · ${fmt(db[i + 2])}</b></span>`);
          }
          return rows.length ? `<div class="sec">Tratados y deudas</div><div class="chips">${rows.join('')}</div>` : '';
        })()}
        <div class="econ-note">Solo lectura: cada gobierno decide su política (imprimir dinero para la guerra, subir impuestos, vender reservas). Tú solo puedes influir de forma indirecta.</div>
      </div>`;
    this.el['econ-detail'].innerHTML = `
      <div class="adetail-head">
        ${emblem(sel, 2)}
        <div class="ttl"><b>${coinName(sel)}</b><small>Gobierno ${CHARACTERS[character].toLowerCase()} · ${state.world.kingdom_leader(sel)}</small></div>
        <span class="age" style="--c:${POLICY_COLORS[policy]}">${POLICIES[policy]}</span>
      </div>
      ${tabBar}
      ${bodyHtml}`;
    this.drawEconCharts(sel);
  }

  private tile(label: string, value: string, sub = '', color = 'var(--text)') {
    return `<div class="stat"><span>${label}</span><b style="color:${color}">${value}</b><small>${sub}</small></div>`;
  }

  private spark(id: string, title: string) {
    return `<div class="spark"><span>${title}</span><canvas id="${id}" width="340" height="96"></canvas></div>`;
  }

  /** Macroeconomía: PIB, paro, desigualdad e inflación, con su evolución. */
  private econMacro(sel: number, f: number[]) {
    const pct = (x: number) => `${(x * 100).toFixed(1)} %`;
    const gini = f[9];
    const k = views.kingdoms();
    const pop = k[sel * KS + 1] ?? 0;
    const growth = f[7];
    return `<div class="econ-body">
      <div class="stat-grid">
        ${this.tile('PIB estimado', fmt(f[6]), `${growth >= 0 ? '+' : ''}${(growth * 100).toFixed(1)} % vs. periodo anterior`, growth < -0.03 ? '#ff9d8a' : growth > 0.03 ? '#8ee08a' : 'var(--text)')}
        ${this.tile('PIB por habitante', pop > 0 ? (f[6] / pop * 100).toFixed(2) : '0', 'por cada 100 personas')}
        ${this.tile('Paro', pct(f[8]), f[8] > 0.2 ? 'enfada a la gente' : 'trabajo suficiente', f[8] > 0.2 ? '#ff9d8a' : 'var(--text)')}
        ${this.tile('Desigualdad (Gini)', gini.toFixed(2), gini > 0.6 ? 'muy alta: alimenta revueltas' : gini > 0.45 ? 'media' : 'baja', gini > 0.6 ? '#ff9d8a' : 'var(--text)')}
        ${this.tile('Inflación', `${f[17] >= 0 ? '+' : ''}${(f[17] * 100).toFixed(1)} %`, 'pérdida de valor de la moneda por periodo', f[17] > 0.05 ? '#ff9d8a' : 'var(--text)')}
        ${this.tile('Población', fmt(pop), `${k[sel * KS + 2] ?? 0} aldeas`)}
      </div>
      <div class="spark-grid">
        ${this.spark('sp-gdp', 'PIB')}${this.spark('sp-unemp', 'Paro')}${this.spark('sp-gini', 'Desigualdad')}${this.spark('sp-rate', 'Tipo de interés')}
      </div>
      <div class="econ-note">El PIB suma el trabajo de la gente (más valioso con edades avanzadas) y el comercio. El paro sale de quien no encuentra oficio; la desigualdad, de cómo se reparte la riqueza entre aldeas.</div>
    </div>`;
  }

  /** Finanzas: banco central, bonos, metales, mercenarios y deuda. */
  private econFinance(sel: number, f: number[], m: number[]) {
    const w = Array.from(state.world.world_fin());
    const db = Array.from(state.world.kingdom_debts(sel));
    let owes = 0;
    let owed = 0;
    for (let i = 0; i < db.length; i += 3) {
      if (db[i] === 1) owes += db[i + 2];
      else owed += db[i + 2];
    }
    const std = ['Mixto (materiales)', 'Patrón oro', 'Patrón plata'][f[3]] ?? 'Mixto';
    const policy = m[5];
    return `<div class="econ-body">
      <div class="sec">Banco central</div>
      <div class="stat-grid">
        ${this.tile('Tipo de interés', `${(f[0] * 100).toFixed(1)} %`, 'sube con la inflación, baja con el paro', f[0] > 0.12 ? '#ffb347' : 'var(--text)')}
        ${this.tile('Rendimiento de bonos', `${(f[11] * 100).toFixed(1)} %`, f[11] > 0.35 ? 'el mercado ya no se fía' : 'lo que exige la gente por prestar', f[11] > 0.25 ? '#ff9d8a' : 'var(--text)')}
        ${this.tile('Bonos en circulación', fmt(f[10]), policy === 6 ? 'emitiendo ahora' : 'deuda interna')}
      </div>
      ${this.spark('sp-rate2', 'Tipo de interés')}
      <div class="sec">Metales monetarios</div>
      <div class="stat-grid">
        ${this.tile('Sistema', std, f[3] ? 'no puede imprimir dinero' : 'respaldo en piedra, cobre, hierro y carbón', f[3] ? '#ffd166' : 'var(--text)')}
        ${this.tile('Oro', f[1].toFixed(1), `vale ${(f[1] * (w[0] ?? 0)).toFixed(0)} · ${(w[0] ?? 0).toFixed(1)} por unidad`)}
        ${this.tile('Plata', f[2].toFixed(1), `vale ${(f[2] * (w[1] ?? 0)).toFixed(0)} · ${(w[1] ?? 0).toFixed(1)} por unidad`)}
      </div>
      <div class="sec">Ejército y deuda</div>
      <div class="stat-grid">
        ${this.tile('Mercenarios', fmt(f[12]), f[12] ? `cuestan ${(f[12] * 0.02).toFixed(2)} por periodo; sin paga se amotinan` : 'ninguno contratado', f[12] ? '#ffa23d' : 'var(--text)')}
        ${this.tile('Debe al exterior', fmt(owes), 'préstamos de otros reinos', owes > 0 ? '#c77dff' : 'var(--text)')}
        ${this.tile('Le deben', fmt(owed), 'préstamos concedidos')}
      </div>
      <div class="econ-note">El banco central de cada reino ajusta los tipos solo. Un patrón oro o plata da confianza pero impide imprimir dinero en las crisis.</div>
    </div>`;
  }

  /** Mercado: comercio, contrabando, evasión, gremios y precios del mundo. */
  private econMarket(_sel: number, f: number[], m: number[]) {
    const w = Array.from(state.world.world_fin());
    const rows = GOODS.map((g, i) => {
      const price = w[10 + i] ?? BASE_PRICE[i];
      const base = BASE_PRICE[i];
      const ratio = price / base;
      const bubble = w[2 + i] ?? 0;
      const col = bubble > 0.1 ? '#ff9d8a' : bubble < -0.1 ? '#7fb8ff' : ratio > 1.3 ? '#ffb347' : '#8ee08a';
      return `<div class="prow"><span>${g}</span><div class="bar"><i style="width:${Math.min(100, ratio * 40)}%;background:${col}"></i></div><b>${price.toFixed(2)}</b><small>${bubble > 0.1 ? 'burbuja' : bubble < -0.1 ? 'hundido' : ''}</small></div>`;
    }).join('');
    return `<div class="econ-body">
      <div class="stat-grid">
        ${this.tile('Exporta', fmt(m[8]), 'este periodo')}
        ${this.tile('Importa', fmt(m[9]), 'este periodo')}
        ${this.tile('Contrabando', fmt(f[4]), f[4] > 0.5 ? 'comercio ilegal bajo embargo' : 'sin actividad', f[4] > 0.5 ? '#ffa23d' : 'var(--text)')}
        ${this.tile('Impuestos evadidos', fmt(f[5]), f[5] > 0.5 ? 'la gente esconde dinero al fisco' : 'poca evasión', f[5] > 0.5 ? '#ffa23d' : 'var(--text)')}
        ${this.tile('Gremios', fmt(f[15]), f[16] ? `${f[16]} en huelga` : 'sin conflictos', f[16] ? '#ff9d8a' : 'var(--text)')}
        ${this.tile('Medidas de precios', f[14] ? 'Precio máximo' : f[13] ? 'Subsidio' : 'Libre', f[14] ? 'la comida está tasada: más contento, menos oferta' : f[13] ? 'el Estado compra comida para el hambre' : 'sin intervención', f[14] || f[13] ? '#ffd166' : 'var(--text)')}
      </div>
      <div class="sec">Precios medios en el mundo</div>
      <div class="prices">${rows}</div>
      <div class="econ-note">Los precios siguen la oferta y la demanda; una burbuja los dispara hasta que revienta. Los gremios encarecen herramientas y armas, regatean impuestos y pueden hacer huelga si hay descontento.</div>
    </div>`;
  }

  /** Mundo: todos los reinos comparados. */
  private econWorld(rows: { id: number; v: number }[]) {
    const w = Array.from(state.world.world_fin());
    const lines = rows
      .map((r) => {
        const f = Array.from(state.world.kingdom_fin(r.id));
        if (!f.length) return '';
        const coin = COINS[state.world.kingdom_money(r.id)[7] ?? 0];
        return `<div class="etr${r.id === this.econKingdom ? ' selected' : ''}" data-econ-k="${r.id}" data-econ-tab="sum">
          <span class="nm">${emblem(r.id, 1)}${kingdomName(r.id)}</span><span>${coin} ${r.v.toFixed(2)}</span><span>${fmt(f[6])}</span><span>${(f[8] * 100).toFixed(0)} %</span><span>${f[9].toFixed(2)}</span><span>${(f[0] * 100).toFixed(1)} %</span><span>${fmt(f[10])}</span><span>${['Mixto', 'Oro', 'Plata'][f[3]] ?? ''}</span>
        </div>`;
      })
      .join('');
    const hot = GOODS.map((g, i) => ((w[2 + i] ?? 0) > 0.1 ? `<span class="chip" style="color:#ff9d8a">Burbuja: ${g}</span>` : (w[2 + i] ?? 0) < -0.1 ? `<span class="chip" style="color:#7fb8ff">Hundido: ${g}</span>` : '')).join('');
    return `<div class="econ-body">
      <div class="etable">
        <div class="eth"><span>Reino</span><span>Moneda</span><span>PIB</span><span>Paro</span><span>Gini</span><span>Tipo</span><span>Bonos</span><span>Patrón</span></div>
        ${lines}
      </div>
      <div class="chips"><span class="chip">Oro<b>${(w[0] ?? 0).toFixed(1)}</b></span><span class="chip">Plata<b>${(w[1] ?? 0).toFixed(1)}</b></span>${hot}</div>
      <div class="econ-note">Pulsa un reino para ver su detalle. Tú no controlas ninguna de estas cifras: solo la guerra, el clima, el terreno y la fe las empujan.</div>
    </div>`;
  }

  private drawEconCharts(sel: number) {
    const root = this.el['econ-detail'];
    const hist = root.querySelector<HTMLCanvasElement>('#econ-chart');
    if (hist) this.drawChart(hist, Array.from(state.world.kingdom_money_hist(sel)));
    const series: [string, number, string][] = [['#sp-gdp', 0, '#f6c343'], ['#sp-unemp', 2, '#ff9d8a'], ['#sp-gini', 3, '#c77dff'], ['#sp-rate', 1, '#7fdcc2'], ['#sp-rate2', 1, '#7fdcc2']];
    for (const [q, which, color] of series) {
      const cv = root.querySelector<HTMLCanvasElement>(q);
      if (cv) this.drawSeries(cv, Array.from(state.world.kingdom_fin_series(sel, which)), color);
    }
  }

  private drawSeries(cv: HTMLCanvasElement, data: number[], color: string) {
    const ctx = cv.getContext('2d')!;
    const { width: w, height: h } = cv;
    ctx.fillStyle = '#161a21';
    ctx.fillRect(0, 0, w, h);
    if (data.length < 2) return;
    const lo = Math.min(...data);
    const hi = Math.max(...data);
    const span = Math.max(hi - lo, 1e-6);
    ctx.lineWidth = 3;
    ctx.strokeStyle = color;
    ctx.beginPath();
    data.forEach((v, i) => {
      const x = (i / (data.length - 1)) * (w - 12) + 6;
      const y = h - 10 - ((v - lo) / span) * (h - 20);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    });
    ctx.stroke();
  }

  private drawChart(cv: HTMLCanvasElement, hist: number[]) {
    const ctx = cv.getContext('2d')!;
    const { width: w, height: h } = cv;
    ctx.clearRect(0, 0, w, h);
    ctx.fillStyle = '#161a21';
    ctx.fillRect(0, 0, w, h);
    if (hist.length < 2) return;
    const lo = Math.min(0.2, ...hist) - 0.05;
    const hi = Math.max(1.4, ...hist) + 0.05;
    const y = (v: number) => h - 8 - ((v - lo) / (hi - lo)) * (h - 16);
    ctx.strokeStyle = 'rgba(255,255,255,0.18)';
    ctx.setLineDash([6, 6]);
    ctx.beginPath();
    ctx.moveTo(0, y(1));
    ctx.lineTo(w, y(1));
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.lineWidth = 3;
    ctx.strokeStyle = '#f6c343';
    ctx.beginPath();
    hist.forEach((v, i) => {
      const x = (i / (hist.length - 1)) * (w - 8) + 4;
      if (i === 0) ctx.moveTo(x, y(v));
      else ctx.lineTo(x, y(v));
    });
    ctx.stroke();
  }

  toggleRanking() {
    this.setOpen(this.el.ranking, !this.isOpen(this.el.ranking));
    this.sync();
    if (this.isOpen(this.el.ranking)) this.renderRanking();
  }

  /** Todos los reinos vivos ordenados por fuerza total, población o poder militar. */
  private renderRanking() {
    if (this.el.ranking.hidden) return;
    const k = views.kingdoms();
    const rows: { id: number; pop: number; age: number; power: number; war: boolean; soldiers: number; mil: number; villages: number }[] = [];
    for (let i = 0; i < k.length; i += KS) {
      if (k[i] === 1) {
        rows.push({ id: i / KS, pop: k[i + 1], villages: k[i + 2], age: k[i + 4], power: k[i + 5], war: k[i + 6] === 1, soldiers: k[i + 7], mil: k[i + 8] });
      }
    }
    const key = this.rankBy;
    rows.sort((a, b) => b[key] - a[key] || b.pop - a.pop);
    const sel = state.selection;
    const col = (k: 'pop' | 'mil') => (key === k ? ' on' : '');
    this.el['ranking-list'].innerHTML = rows.length
      ? `<div class="rhead"><span></span><span></span><span>Reino</span><span class="${col('pop').trim()}">Pob.</span><span class="${col('mil').trim()}">Mil.</span></div>` +
        rows
          .map(
            (r, i) => `<button class="rrow${sel?.kind === 'kingdom' && sel.id === r.id ? ' selected' : ''}" data-kingdom="${r.id}" data-tip="${AGE_NAMES[r.age]} · ${fmt(r.villages)} poblados">
              <span class="rank">${i + 1}</span>
              ${emblem(r.id, 1)}
              <span class="nm">${r.war ? `<span class="war">${icon('sword', 16)}</span>` : ''}${kingdomName(r.id)}</span>
              <b class="c${col('pop')}">${fmt(r.pop)}</b>
              <b class="c mil${col('mil')}">${fmt(r.soldiers)}</b>
            </button>`,
          )
          .join('')
      : '<div class="empty">Aún no hay reinos.</div>';
  }

  toggleChronicle() {
    this.setOpen(this.el.chronicle, !this.isOpen(this.el.chronicle));
    this.sync();
  }

  toggleMinimap() {
    this.setOpen(this.el['minimap-wrap'], !this.isOpen(this.el['minimap-wrap']));
    this.sync();
    this.sizeMinimap();
  }

  get atlasOpen() {
    return !this.el.atlas.hidden;
  }

  toggleAtlas() {
    this.setOpen(this.el.atlas, !this.isOpen(this.el.atlas));
    this.el.actions.querySelector('[data-act="atlas"]')!.classList.toggle('active', this.isOpen(this.el.atlas));
    if (this.isOpen(this.el.atlas)) this.renderAtlas(true);
  }

  /** Cambia el nombre en el sitio: sustituye el texto por un campo hasta Intro, Esc o perder el foco. */
  private startRename(btn: HTMLElement) {
    const [type, idStr] = btn.dataset.rename!.split(':');
    const id = Number(idStr);
    const target = btn.closest('[data-name-holder]')?.querySelector<HTMLElement>('.nm');
    if (!target || this.editing) return;
    const input = document.createElement('input');
    input.className = 'name-input';
    input.maxLength = 24;
    input.value = type === 'k' ? kingdomName(id) : villageName(id);
    target.replaceWith(input);
    input.focus();
    input.select();
    this.editing = true;
    let done = false;
    const finish = (save: boolean) => {
      if (done) return;
      done = true;
      this.editing = false;
      if (save) this.act.rename(type === 'k' ? 'kingdom' : 'village', id, input.value);
      this.refresh();
    };
    input.addEventListener('keydown', (e) => {
      e.stopPropagation();
      if (e.key === 'Enter') finish(true);
      else if (e.key === 'Escape') finish(false);
    });
    input.addEventListener('blur', () => finish(true));
  }

  /** Lista de reinos a la izquierda; a la derecha el reino elegido con sus ciudades y pueblos. */
  private renderAtlas(force = false) {
    if (this.el.atlas.hidden || (this.editing && !force)) return;
    if (this.editing) return;
    const kingdoms = views.kingdoms();
    const villages = views.villages();
    const rows: { id: number; pop: number; villages: number; age: number; power: number }[] = [];
    for (let k = 0; k < kingdoms.length; k += KS) {
      if (kingdoms[k] === 1) rows.push({ id: k / KS, pop: kingdoms[k + 1], villages: kingdoms[k + 2], age: kingdoms[k + 4], power: kingdoms[k + 5] });
    }
    rows.sort((a, b) => b.power - a.power);
    if (this.atlasKingdom === null || !rows.some((r) => r.id === this.atlasKingdom)) this.atlasKingdom = rows[0]?.id ?? null;

    this.el['atlas-kingdoms'].innerHTML = rows.length
      ? rows
          .map(
            (r) => `<div class="arow${r.id === this.atlasKingdom ? ' selected' : ''}" data-atlas-k="${r.id}">
              ${emblem(r.id, 1)}
              <span class="grow-txt"><span class="nm">${kingdomName(r.id)}</span></span>
              <span class="num">${fmt(r.pop)}<small>${fmt(r.villages)} pob.</small></span>
            </div>`,
          )
          .join('')
      : '<div class="empty">Aún no hay reinos.</div>';

    const sel = rows.find((r) => r.id === this.atlasKingdom);
    if (!sel) {
      this.el['atlas-detail'].innerHTML = '<div class="empty">Funda un reino poniendo humanos en el mapa.</div>';
      return;
    }
    const mine: { id: number; pop: number; level: number; age: number }[] = [];
    for (let v = 0; v < villages.length; v += VS) {
      if (villages[v + 5] === 1 && villages[v + 2] === sel.id) mine.push({ id: v / VS, pop: villages[v + 3], level: villages[v + 4], age: villages[v + 6] });
    }
    mine.sort((a, b) => b.level - a.level || b.pop - a.pop);
    const capital = kingdoms[sel.id * KS + 3];
    this.el['atlas-detail'].innerHTML = `
      <div class="adetail-head">
        ${emblem(sel.id, 2)}
        <div class="ttl">
          <div class="titlerow" data-name-holder><b>Reino de <span class="nm">${kingdomName(sel.id)}</span></b>
            <button class="pen" data-rename="k:${sel.id}" data-tip="Renombrar">${icon('pencil', 14)}</button></div>
          <small>${fmt(sel.pop)} hab. · ${fmt(mine.length)} poblados · fuerza ${fmt(sel.power)}</small>
        </div>
        ${agePill(sel.age)}
      </div>
      <div class="vlist">
        ${mine
          .map(
            (v) => `<div class="vrow" data-village="${v.id}" data-name-holder>
              <span class="lvl">${v.id === capital ? '★ ' : ''}${LEVELS[v.level]}</span>
              <span class="nm">${villageName(v.id)}</span>
              <button class="pen" data-rename="v:${v.id}" data-tip="Renombrar">${icon('pencil', 14)}</button>
              <span class="num">${fmt(v.pop)}<small style="color:${AGE_COLORS[v.age]}">${AGE_NAMES[v.age]}</small></span>
            </div>`,
          )
          .join('')}
      </div>`;
  }

  private cat: ToolGroup = 'life';
  private flyCat: ToolGroup | null = null;
  private lastToolId = '';
  /** Hasta cuándo se permite repintar aunque el ratón esté sobre un botón (justo después de una pulsación). */
  private forceRenderUntil = 0;
  private replayTimer = 0;

  /** Repetición: recorre los sucesos del historial en orden cronológico llevando la cámara a cada uno. */
  private toggleReplay() {
    if (this.replayTimer) {
      clearInterval(this.replayTimer);
      this.replayTimer = 0;
      this.toast('Repetición detenida');
      return;
    }
    const list = this.chronicle
      .filter((c) => (c.x || c.y) && (this.histFilter === 'all' || this.histFilter === 'saga' || (CATS[c.cat ?? 'kingdom']?.group ?? 'realm') === this.histFilter))
      .slice(0, 80)
      .reverse();
    if (!list.length) {
      this.toast('No hay sucesos con lugar para repetir', 'warn');
      return;
    }
    let i = 0;
    this.toast(`Repetición: ${list.length} sucesos`);
    this.replayTimer = window.setInterval(() => {
      const e = list[i++];
      if (!e) {
        clearInterval(this.replayTimer);
        this.replayTimer = 0;
        this.toast('Fin de la repetición');
        return;
      }
      this.act.focus(e.x, e.y, 6 * devicePixelRatio);
      this.toast(`Año ${e.year} · ${e.html.replace(/<[^>]+>/g, '')}`);
    }, 2600);
  }

  private milFocus: number | null = null;
  private dipFocus: number | null = null;
  private kingdomMenu: (k: number) => void = () => {};

  /** El menú contextual de un reino lo monta main.ts; la interfaz solo sabe pedirlo. */
  setKingdomMenuOpener(fn: (k: number) => void) {
    this.kingdomMenu = fn;
  }

  openKingdomMenuAt(k: number) {
    this.kingdomMenu(k);
  }

  openEconomy(k: number) {
    this.econKingdom = k;
    if (!this.isOpen(this.el.economy)) this.toggleEconomy();
    else this.renderEconomy();
  }

  openAtlas(k: number) {
    this.atlasKingdom = k;
    if (!this.isOpen(this.el.atlas)) this.toggleAtlas();
    else this.renderAtlas(true);
  }

  openMilitary(k: number | null = null) {
    this.milFocus = k;
    if (!this.isOpen(this.el.military)) this.setOpen(this.el.military, true);
    this.renderMilitary();
  }

  openDiplomacy(k: number | null = null) {
    this.dipFocus = k;
    if (!this.isOpen(this.el.diplomacy)) this.setOpen(this.el.diplomacy, true);
    this.renderDiplomacy();
  }

  openGov() {
    if (!this.isOpen(this.el.gov)) this.setOpen(this.el.gov, true);
    this.renderGov();
  }

  toggleGov() {
    this.setOpen(this.el.gov, !this.isOpen(this.el.gov));
    if (this.isOpen(this.el.gov)) this.renderGov();
    if (this.isOpen(this.el.insight)) this.renderInsight();
    this.sync();
  }

  /** Órdenes del jugador desde la ventana de gobierno. */
  private govAction(cmd: string) {
    const w = state.world;
    const [what, arg, extra] = cmd.split(':');
    const info = Array.from(w.player_info());
    if (what === 'stop') {
      w.set_player(-1);
      this.toast('Vuelves a ser un dios sin reino');
    } else if (what === 'tax') w.player_set_tax((info[0] ?? 0.1) + Number(arg));
    else if (what === 'policy') w.player_set_policy(Number(arg));
    else if (what === 'focus') w.player_set_focus(Number(arg));
    else if (what === 'draft') w.player_set_draft((info[3] ?? 1) + Number(arg));
    else if (what === 'treaty') {
      const code = w.player_propose(Number(arg), Number(extra));
      this.toast(code === 0 ? 'Tratado firmado' : code === 1 ? 'Rechazado: no se fían de ti' : 'No es posible ahora', code === 0 ? 'ok' : 'warn');
    } else if (what === 'cancel') w.player_cancel_treaty(Number(arg), Number(extra));
    else if (what === 'war') this.act.diplomacy(w.player_kingdom(), Number(arg), true);
    else if (what === 'peace') this.act.diplomacy(w.player_kingdom(), Number(arg), false);
    this.renderGov();
  }

  /** Ventana de gobierno: mandos del reino, diplomacia, objetivos y gabinete del reino que gobierna el jugador. */
  private renderGov() {
    const w = state.world;
    const k = w.player_kingdom();
    if (k < 0) {
      this.el['gov-sub'].textContent = 'sin reino';
      this.el['gov-body'].innerHTML = '<div class="empty">Ahora eres un dios sin reino. Haz clic derecho en un reino y elige «Gobernar este reino» para gobernarlo: fijarás impuestos, investigación, ejército y tratados, y el resto del mundo seguirá con su IA.</div>';
      return;
    }
    const info = Array.from(w.player_info());
    const pol = ['Equilibrada', 'Imprime dinero', 'Sube impuestos', 'Vende reservas', 'Austeridad', 'Pide préstamos', 'Emite bonos'];
    const rel = Array.from(w.kingdom_relations(k));
    const goals = Array.from(w.player_goals());
    const cab = w.kingdom_cabinet(k).split('\n').filter(Boolean);
    const en = Array.from(w.kingdom_energy(k));
    this.el['gov-sub'].textContent = kingdomName(k);
    const tech = TECHS.map((t, i) => `<button class="chipbtn${info[2] === i ? ' on' : ''}" data-gov="focus:${i}">${t.name}</button>`).join('');
    const neighbours = [];
    for (let i = 0; i < rel.length; i += 4) {
      const o = rel[i];
      const war = rel[i + 1] === 1;
      neighbours.push(`<div class="wrow">${emblem(o, 1)}<a data-kingdom="${o}">${kingdomName(o)}</a><span class="grow-txt"><small>${war ? 'En guerra' : 'En paz'} · fuerza ${fmt(rel[i + 2])}</small></span>
        ${war ? `<button class="dbtn peace" data-gov="peace:${o}">${icon('sprout', 16)}Paz</button>` : `<button class="chipbtn" data-gov="treaty:1:${o}">Comercio</button><button class="chipbtn" data-gov="treaty:5:${o}">Pacto</button><button class="chipbtn" data-gov="treaty:6:${o}">Alianza</button><button class="chipbtn" data-gov="treaty:3:${o}">Embargo</button><button class="dbtn" data-gov="war:${o}">${icon('sword', 16)}Guerra</button>`}</div>`);
    }
    const goalRows = [];
    for (let g = 0; g < goals.length; g += 2) goalRows.push(`<div class="wrow"><span class="grow-txt">${w.goal_name(g / 2)}</span><div class="mini"><i class="${goals[g + 1] ? 'ok' : 'food'}" style="width:${Math.round(goals[g] * 100)}%"></i></div>${goals[g + 1] ? '✔' : ''}</div>`);
    this.el['gov-body'].innerHTML = `
      <div class="sec">Mandos del reino</div>
      <div class="wrow"><span class="grow-txt">Impuestos</span><button class="chipbtn" data-gov="tax:-0.01">−</button><b>${Math.round((info[0] ?? 0) * 100)} %</b><button class="chipbtn" data-gov="tax:0.01">+</button></div>
      <div class="wrow"><span class="grow-txt">Reclutamiento militar</span><button class="chipbtn" data-gov="draft:-0.1">−</button><b>${Math.round((info[3] ?? 1) * 100)} %</b><button class="chipbtn" data-gov="draft:0.1">+</button></div>
      <div class="wrow"><span class="grow-txt">Tesoro</span><b>${fmt(info[4] ?? 0)}</b></div>
      <div class="sec">Política monetaria</div>
      <div class="chips">${pol.map((n, i) => `<button class="chipbtn${info[1] === i ? ' on' : ''}" data-gov="policy:${i}">${n}</button>`).join('')}</div>
      <div class="sec">Foco de investigación</div>
      <div class="chips"><button class="chipbtn${info[2] === -1 ? ' on' : ''}" data-gov="focus:-1">Automático</button>${tech}</div>
      ${en.length ? `<div class="sec">Energía</div><div class="wrow"><span class="grow-txt">Demanda ${fmt(en[0])} · oferta ${fmt(en[1])}</span><small>carbón ${fmt(en[2])} · petróleo ${fmt(en[3])} · renovables ${fmt(en[4])}</small>${en[5] ? '<b class="bad">CRISIS</b>' : ''}</div>` : ''}
      <div class="sec">Diplomacia</div>${neighbours.join('') || '<div class="empty">Sin vecinos con frontera.</div>'}
      <div class="sec">Objetivos</div>${goalRows.join('')}
      ${cab.length ? `<div class="sec">Gabinete</div>${cab.map((l) => { const [r, n, lo] = l.split('\t'); return `<div class="wrow"><span class="grow-txt">${r}</span><b>${n}</b><div class="mini"><i class="${Number(lo) < 0.3 ? 'warn' : 'ok'}" style="width:${Math.round(Number(lo) * 100)}%"></i></div></div>`; }).join('')}` : ''}
      <button class="wide" data-gov="stop">${icon('x', 16)}Dejar de gobernar</button>`;
  }

  private history: { pop: number; villages: number; kingdoms: number; pollution: number; warming: number; nukes: number; wars: number }[] = [];
  private insightBuilt = false;
  private achKey = '';

  /** Una muestra de las estadísticas del mundo (se guarda una por cada 400 ticks). */
  pushSample(s: { pop: number; villages: number; kingdoms: number; pollution: number; warming: number; nukes: number; wars: number }) {
    this.history.push(s);
    if (this.history.length > 400) this.history.shift();
  }

  toggleInsight() {
    this.setOpen(this.el.insight, !this.isOpen(this.el.insight));
    this.insightBuilt = false;
    if (this.isOpen(this.el.insight)) this.renderInsight();
    this.sync();
  }

  /** Gráficas de la historia del mundo y lista de logros. */
  private renderInsight() {
    if (!this.insightBuilt) {
      this.insightBuilt = true;
      this.achKey = '';
      this.el['insight-body'].innerHTML = `<div class="sec">Historia del mundo</div>
        <div class="charts">${['Población', 'Poblados y reinos', 'Contaminación y calentamiento', 'Guerras y bombas usadas'].map((t, i) => `<div class="chart"><b>${t}</b><canvas data-chart="${i}" width="520" height="200"></canvas></div>`).join('')}</div>
        <div class="sec">Logros</div><div id="ach-list"></div>`;
    }
    const line = (cv: HTMLCanvasElement, series: { data: number[]; color: string }[]) => {
      const g = cv.getContext('2d');
      if (!g) return;
      g.clearRect(0, 0, cv.width, cv.height);
      g.strokeStyle = 'rgba(255,255,255,0.12)';
      g.lineWidth = 1;
      for (let i = 1; i < 4; i++) {
        g.beginPath();
        g.moveTo(0, (cv.height * i) / 4);
        g.lineTo(cv.width, (cv.height * i) / 4);
        g.stroke();
      }
      for (const s of series) {
        if (s.data.length < 2) continue;
        const max = Math.max(1, ...s.data);
        g.strokeStyle = s.color;
        g.lineWidth = 2.5;
        g.beginPath();
        s.data.forEach((v, i) => {
          const x = (i / (s.data.length - 1)) * (cv.width - 6) + 3;
          const y = cv.height - 6 - (v / max) * (cv.height - 14);
          if (i === 0) g.moveTo(x, y);
          else g.lineTo(x, y);
        });
        g.stroke();
        g.fillStyle = s.color;
        g.font = '14px sans-serif';
        g.fillText(fmt(s.data[s.data.length - 1]), cv.width - 60, 16 + series.indexOf(s) * 16);
      }
    };
    const h = this.history;
    const c = (i: number) => this.el['insight-body'].querySelector<HTMLCanvasElement>(`[data-chart="${i}"]`);
    const c0 = c(0);
    const c1 = c(1);
    const c2 = c(2);
    const c3 = c(3);
    if (c0) line(c0, [{ data: h.map((x) => x.pop), color: '#7fd6ff' }]);
    if (c1) line(c1, [{ data: h.map((x) => x.villages), color: '#8ee08a' }, { data: h.map((x) => x.kingdoms), color: '#ffd166' }]);
    if (c2) line(c2, [{ data: h.map((x) => x.pollution), color: '#b6b0a8' }, { data: h.map((x) => x.warming), color: '#ff7a5b' }]);
    if (c3) line(c3, [{ data: h.map((x) => x.wars), color: '#ff6b5b' }, { data: h.map((x) => x.nukes), color: '#b6f26b' }]);
    const key = ACHIEVEMENTS.map((a) => (isUnlocked(a.id) ? 1 : 0)).join('');
    if (key !== this.achKey) {
      this.achKey = key;
      const done = ACHIEVEMENTS.filter((a) => isUnlocked(a.id)).length;
      this.el['insight-sub'].textContent = `${done} / ${ACHIEVEMENTS.length} logros`;
      const list = this.el['insight-body'].querySelector('#ach-list');
      if (list) list.innerHTML = ACHIEVEMENTS.map((a) => `<div class="ach${isUnlocked(a.id) ? '' : ' locked'}">${icon(isUnlocked(a.id) ? 'trophy' : 'x', 18)}<span><b>${a.title}</b><small>${a.desc}</small></span></div>`).join('');
    }
  }

  private worldTab: 'space' | 'expl' | 'fig' | 'quest' = 'space';

  toggleWorld() {
    this.setOpen(this.el.world, !this.isOpen(this.el.world));
    if (this.isOpen(this.el.world)) this.renderWorld();
    this.sync();
  }

  /** Ventana Mundo: Luna y Marte con sus colonias, descubrimientos por mar y personajes de la historia. */
  private renderWorld() {
    const w = state.world;
    const body = this.el['world-body'];
    const kingdoms = views.kingdoms();
    const nk = kingdoms.length / KS;
    const tag = (k: number) => (k < 0 ? '<span class="chip">Libre</span>' : this.kingdomTag(k));
    if (this.worldTab === 'space') {
      const ms = Array.from(w.space_milestones());
      const year = Math.floor(w.tick_count() / 800) + 1;
      const row = (name: string, first: number, tick: number, need: string) =>
        `<div class="wrow"><span class="grow-txt"><b>${name}</b><br><small>${first < 0 ? need : `Primero en llegar: ${kingdomName(first)} · año ${Math.floor(tick / 800) + 1}`}</small></span>${first < 0 ? '<small>pendiente</small>' : tag(first)}</div>`;
      this.el['world-sub'].textContent = `año ${year}`;
      body.innerHTML = `<div class="sec">Carrera espacial</div>
        ${row('Pisar la Luna', ms[0], ms[1], 'Exige técnica espacial 2 y fondos.')}
        ${row('Llegar a Marte', ms[2], ms[3], 'Logro complejo: técnica espacial 4, mucho dinero y que alguien lleve tiempo en la Luna.')}`;
    } else if (this.worldTab === 'quest') {
      const lines = w.quests_info().split('\n').filter(Boolean);
      const rec = Array.from(w.quest_record());
      const rows = lines.map((l) => {
        const [state, , k, left, reward, text] = l.split('\t');
        const st = Number(state);
        const badge = st === 0 ? `<small>${Math.max(0, Math.round(Number(left) / 800))} años · +${reward} fe</small>` : st === 1 ? `<b class="ok">CUMPLIDA +${reward}</b>` : '<b class="bad">FALLIDA</b>';
        return `<div class="wrow${st ? ' done' : ''}">${icon(st === 1 ? 'trophy' : st === 2 ? 'skull' : 'target')}<span class="grow-txt">${text}</span>${this.kingdomTag(Number(k))}${badge}</div>`;
      });
      this.el['world-sub'].textContent = `${rec[0]} cumplidas · ${rec[1]} fallidas`;
      body.innerHTML = `<div class="sec">Misiones del dios</div>${rows.join('') || '<div class="empty">Aún no hay desafíos. Aparecerán cuando haya reinos en apuros.</div>'}`;
    } else if (this.worldTab === 'expl') {
      const ci = Array.from(w.continents_info());
      const known: number[][] = [];
      for (let k = 0; k < nk; k++) if (kingdoms[k * KS + 1] > 0) known.push(Array.from(w.kingdom_explored(k)));
      const rows: string[] = [];
      for (let i = 0; i < ci.length; i += 4) {
        const id = ci[i];
        const who: number[] = [];
        known.forEach((l, k) => l.includes(id) && who.push(k));
        const alive: number[] = [];
        for (let k = 0; k < nk; k++) if (kingdoms[k * KS + 1] > 0) alive.push(k);
        const owners = alive.filter((k) => known[alive.indexOf(k)]?.includes(id)).slice(0, 4);
        rows.push(`<div class="wrow"><span class="grow-txt"><b>${w.continent_name_of(id)}</b> · ${fmt(ci[i + 3])} tiles</span><span class="chips">${owners.map((k) => this.kingdomTag(k)).join('')}</span><button class="chipbtn" data-wbody="${ci[i + 1]},${ci[i + 2]}">Ver</button></div>`);
      }
      const ex = Array.from(w.expeditions_info());
      const ships: string[] = [];
      for (let i = 0; i < ex.length; i += 9) ships.push(`<div class="wrow"><span class="grow-txt">${ex[i + 6] === 1 ? 'Colonos' : 'Expedición'} de ${kingdomName(ex[i + 5])}</span><small>${Math.round(ex[i + 4] * 100)} %</small></div>`);
      this.el['world-sub'].textContent = `${ci.length / 4} continentes`;
      body.innerHTML = `<div class="sec">Barcos en ruta (${ships.length})</div>${ships.join('') || '<div class="empty">Ningún barco de exploración navega ahora.</div>'}<div class="sec">Continentes y quién los conoce</div>${rows.join('')}`;
    } else {
      const lines = w.figures_list().split('\n').filter(Boolean);
      const rows = lines.map((l) => {
        const [kind, k, name, born, died, bio, work] = l.split('\t');
        const ic = ['sword', 'star', 'book', 'map'][Number(kind)] ?? 'users';
        const life = `año ${Math.floor(Number(born) / 800) + 1}${Number(died) ? ` – ${Math.floor(Number(died) / 800) + 1}` : ' · vive'}`;
        return `<div class="wrow">${icon(ic)}<span class="grow-txt"><b>${name}</b> · ${w.figure_kind_name(Number(kind))}<br><small>${bio}${work ? '' : ''} · ${life}</small></span>${this.kingdomTag(Number(k))}</div>`;
      });
      this.el['world-sub'].textContent = `${lines.length} personajes`;
      body.innerHTML = `<div class="sec">Personajes de la historia</div>${rows.join('') || '<div class="empty">Todavía no ha destacado nadie. Los héroes surgen en la guerra, los profetas con el descontento y los sabios en las ciudades con bibliotecas.</div>'}`;
    }
  }

  toggleMilitary() {
    this.milFocus = null;
    this.setOpen(this.el.military, !this.isOpen(this.el.military));
    if (this.isOpen(this.el.military)) this.renderMilitary();
    this.sync();
  }

  toggleDiplomacy() {
    this.dipFocus = null;
    this.setOpen(this.el.diplomacy, !this.isOpen(this.el.diplomacy));
    if (this.isOpen(this.el.diplomacy)) this.renderDiplomacy();
    this.sync();
  }

  /** Ventana Militar: guerras en curso y ejércitos de todos los reinos. */
  private renderMilitary() {
    const w = state.world;
    const wars = Array.from(w.wars_info());
    const now = w.tick_count();
    const warRows: string[] = [];
    for (let i = 0; i < wars.length; i += 3) {
      const [a, b, start] = [wars[i], wars[i + 1], wars[i + 2]];
      if (this.milFocus !== null && a !== this.milFocus && b !== this.milFocus) continue;
      const label = w.war_label(a, b) || 'Guerra';
      const years = Math.max(0, Math.floor((now - start) / 800));
      warRows.push(`<div class="wrow">${emblem(a, 1)}<a data-kingdom="${a}">${kingdomName(a)}</a><i class="vs">contra</i>${emblem(b, 1)}<a data-kingdom="${b}">${kingdomName(b)}</a>
        <span class="grow-txt"><small>${label} · ${years} ${years === 1 ? 'año' : 'años'}</small></span>
        <button class="dbtn peace" data-peace="${a}:${b}">${icon('sprout', 16)}Paz</button></div>`);
    }
    const kingdoms = views.kingdoms();
    const rows: { id: number; power: number }[] = [];
    for (let k = 0; k < kingdoms.length; k += KS) if (kingdoms[k] === 1) rows.push({ id: k / KS, power: kingdoms[k + 5] });
    rows.sort((x, y) => y.power - x.power);
    const strat = ['Defensiva', 'Frontal', 'Relámpago', 'Capital', 'Guerrilla'];
    const trait = ['Audaz', 'Cauto', 'Estratega', 'Carismático'];
    const body = rows
      .slice(0, 16)
      .map(({ id }) => {
        const a = Array.from(w.kingdom_army(id));
        const m = Array.from(w.kingdom_war(id));
        const x = Array.from(w.kingdom_war2(id));
        if (!a.length) return '';
        const gen = w.kingdom_general(id);
        const soldiers = a[0] + a[1] + a[2] + a[3];
        return `<tr class="${this.milFocus === id ? 'focus' : ''}" data-kingdom="${id}">
          <td>${emblem(id, 1)}${kingdomName(id)}</td>
          <td>${m[3] === 1 ? `<b class="bad">${strat[m[0]] ?? ''}</b>` : 'En paz'}</td>
          <td>${fmt(soldiers)}<small>${fmt(a[0])}/${fmt(a[1])}/${fmt(a[2])}/${fmt(a[3])}${a[7] ? `/${fmt(a[7])}` : ''}</small></td>
          <td><div class="mini"><i class="${a[4] < 25 ? 'warn' : 'ok'}" style="width:${a[4]}%"></i></div></td>
          <td>${m[3] === 1 ? `<div class="mini"><i class="${m[2] < 25 ? 'warn' : 'ok'}" style="width:${m[2]}%"></i></div>` : '—'}</td>
          <td>${gen ? `${gen}<small>${trait[a[5]] ?? ''} · ${fmt(a[6])} victorias</small>` : '—'}</td>
          <td>${x[4] >= 1 ? `${fmt(x[0])}${x[7] ? `<small>${fmt(x[7])} en vuelo</small>` : ''}` : '—'}</td>
          <td>${x[5] >= 1 ? fmt(x[1]) : '—'}</td>
          <td>${x[2] > 3 ? `<b class="${x[2] > 50 ? 'bad' : ''}">${fmt(x[2])}</b>` : '—'}</td>
        </tr>`;
      })
      .join('');
    this.el['military-sub'].textContent = `${wars.length / 3} guerras activas`;
    this.el['military-body'].innerHTML = `
      <div class="sec">Guerras en curso${this.milFocus !== null ? ` de ${kingdomName(this.milFocus)}` : ''}</div>
      ${warRows.length ? warRows.join('') : '<div class="empty">El mundo está en paz.</div>'}
      <div class="sec">Ejércitos</div>
      <table class="wtable"><thead><tr><th>Reino</th><th>Estado</th><th>Soldados<small>inf / arq / cab / art / blind.</small></th><th>Suministros</th><th>Moral</th><th>General</th><th>Aviación</th><th>Bombas</th><th>Mala fama</th></tr></thead><tbody>${body}</tbody></table>`;
  }

  /** Ventana Diplomacia: tratados, pactos de no agresión, leyes de guerra y reputación. */
  private renderDiplomacy() {
    const w = state.world;
    const now = w.tick_count();
    const tr = Array.from(w.treaties_info());
    const rows: string[] = [];
    const pacts: string[] = [];
    for (let i = 0; i < tr.length; i += 4) {
      const [kind, a, b, since] = [tr[i], tr[i + 1], tr[i + 2], tr[i + 3]];
      if (this.dipFocus !== null && a !== this.dipFocus && b !== this.dipFocus) continue;
      const name = TREATIES[kind] ?? 'Tratado';
      const dir = kind === 3 || kind === 4 ? `${emblem(a, 1)}<a data-kingdom="${a}">${kingdomName(a)}</a><i class="vs">→</i>${emblem(b, 1)}<a data-kingdom="${b}">${kingdomName(b)}</a>` : `${emblem(a, 1)}<a data-kingdom="${a}">${kingdomName(a)}</a><i class="vs">y</i>${emblem(b, 1)}<a data-kingdom="${b}">${kingdomName(b)}</a>`;
      if (kind === 5) {
        const left = Math.max(0, Math.ceil((6000 - (now - since)) / 800));
        pacts.push(`<div class="wrow">${dir}<span class="grow-txt"><small>Pacto de no agresión · caduca en ${left} ${left === 1 ? 'año' : 'años'}</small></span></div>`);
      } else rows.push(`<div class="wrow">${dir}<span class="grow-txt"><small>${name}</small></span></div>`);
    }
    const kingdoms = views.kingdoms();
    const laws: string[] = [];
    const infamy: { id: number; v: number }[] = [];
    for (let k = 0; k < kingdoms.length; k += KS) {
      if (kingdoms[k] !== 1) continue;
      const id = k / KS;
      const x = Array.from(w.kingdom_war2(id));
      if (!x.length) continue;
      if (x[2] > 3) infamy.push({ id, v: x[2] });
      if ((x[3] & 3) !== 0 && (this.dipFocus === null || this.dipFocus === id)) {
        laws.push(`<span class="chip">${kingdomName(id)}<b>${[(x[3] & 1) !== 0 ? 'Convención' : '', (x[3] & 2) !== 0 ? 'No proliferación' : ''].filter(Boolean).join(' + ')}</b></span>`);
      }
    }
    infamy.sort((p, q) => q.v - p.v);
    this.el['diplomacy-sub'].textContent = this.dipFocus !== null ? kingdomName(this.dipFocus) : 'todos los reinos';
    this.el['diplomacy-body'].innerHTML = `
      ${this.dipFocus !== null ? `<button class="chipbtn" data-dip-all>Mostrar todos los reinos</button>` : ''}
      <div class="sec">Pactos de no agresión</div>${pacts.length ? pacts.join('') : '<div class="empty">Ningún pacto vigente.</div>'}
      <div class="sec">Tratados comerciales</div>${rows.length ? rows.join('') : '<div class="empty">Sin tratados.</div>'}
      <div class="sec">Leyes de guerra firmadas</div><div class="chips">${laws.length ? laws.join('') : '<span class="empty">Nadie las ha firmado todavía.</span>'}</div>
      <div class="sec">Mala fama</div>${infamy.length ? infamy.slice(0, 8).map((x) => `<div class="wrow">${emblem(x.id, 1)}<a data-kingdom="${x.id}">${kingdomName(x.id)}</a><span class="grow-txt"><div class="mini"><i class="${x.v > 50 ? 'warn' : 'food'}" style="width:${x.v}%"></i></div></span></div>`).join('') : '<div class="empty">Ningún reino con mala reputación.</div>'}`;
  }
  private lastTool: Partial<Record<ToolGroup, string>> = {};

  /** Abre una categoría de la barra inferior: recuerda la última herramienta que se usó en ella. */
  setCat(cat: ToolGroup) {
    const list = TOOLS.filter((t) => t.group === cat);
    const id = this.lastTool[cat] && list.some((t) => t.id === this.lastTool[cat]) ? this.lastTool[cat]! : list[0].id;
    this.act.selectTool(id);
  }

  /** Tab: pasa a la siguiente categoría. */
  cycleGroup() {
    const i = GROUPS.findIndex((g) => g.id === this.cat);
    this.setCat(GROUPS[(i + 1) % GROUPS.length].id);
  }

  /** Herramientas de la categoría activa (las que responden a las teclas 1 a 9). */
  groupTools() {
    return TOOLS.filter((t) => t.group === this.cat);
  }

  private renderFlyout() {
    if (this.flyCat === this.cat) return;
    this.flyCat = this.cat;
    const list = this.groupTools();
    this.setOpen(this.el.flyout, this.cat !== 'look');
    this.el.flyout.innerHTML = list
      .map(
        (t, i) => `<button class="tool chip-in" style="--i:${i}" data-tool="${t.id}" data-cost="${t.cost ?? 0}" data-tip="${t.tip}">
          <span class="tool-ic" style="color:${t.color}">${icon(t.icon, 28)}</span>
          <span class="tool-name">${t.label}</span>
          ${t.cost ? `<em class="cost">${t.cost}</em>` : ''}
          ${i < 9 ? `<kbd>${i + 1}</kbd>` : ''}
        </button>`,
      )
      .join('');
  }

  /** Las herramientas que cuestan más fe de la que hay se atenúan. */
  private markAffordable() {
    const faith = state.world.faith();
    this.el.flyout.querySelectorAll<HTMLElement>('[data-cost]').forEach((b) => b.classList.toggle('poor', Number(b.dataset.cost) > faith));
  }

  /** Refleja en los controles el estado actual (herramienta, velocidad, interruptores). */
  sync() {
    const { tool, speed, paused } = state;
    if (this.lastToolId !== tool.id) sfx.tool();
    this.lastToolId = tool.id;
    this.cat = tool.group;
    this.lastTool[tool.group] = tool.id;
    this.renderFlyout();
    this.markAffordable();
    this.el.toolbar.querySelectorAll<HTMLElement>('[data-cat]').forEach((b) => b.classList.toggle('active', b.dataset.cat === this.cat));
    this.el.flyout.querySelectorAll<HTMLElement>('[data-tool]').forEach((b) => b.classList.toggle('active', b.dataset.tool === tool.id));
    this.el.speeds.querySelectorAll<HTMLElement>('[data-speed]').forEach((b) => b.classList.toggle('active', !paused && Number(b.dataset.speed) === speed));
    const p = this.el.speeds.querySelector<HTMLElement>('[data-pause]')!;
    p.innerHTML = icon(paused ? 'play' : 'pause', 16);
    p.classList.toggle('active', paused);
    const mark = (act: string, on: boolean) => this.el.menu.querySelector(`[data-act="${act}"]`)?.classList.toggle('active', on);
    mark('territory', state.showTerritory);
    mark('names', state.showNames);
    mark('resources', state.showResources);
    mark('chronicle', this.isOpen(this.el.chronicle));
    mark('ranking', this.isOpen(this.el.ranking));
    mark('economy', this.isOpen(this.el.economy));
    this.el.actions.querySelector('[data-act="military"]')?.classList.toggle('active', this.isOpen(this.el.military));
    this.el.actions.querySelector('[data-act="world"]')?.classList.toggle('active', this.isOpen(this.el.world));
    this.el.actions.querySelector('[data-act="gov"]')?.classList.toggle('active', this.isOpen(this.el.gov));
    this.el.actions.querySelector('[data-act="insight"]')?.classList.toggle('active', this.isOpen(this.el.insight));
    this.el.actions.querySelector('[data-act="diplomacy"]')?.classList.toggle('active', this.isOpen(this.el.diplomacy));
    mark('bigalerts', state.bigAlerts);
    mark('allnotices', state.allNotices);
    this.el.actions.querySelector('[data-act="ranking"]')?.classList.toggle('active', this.isOpen(this.el.ranking));
    mark('minimap', this.isOpen(this.el['minimap-wrap']));
    mark('sound', sfx.enabled);
    mark('warmap', state.showWar);
    mark('spectator', state.spectator);
    mark('music', ambient.enabled);
    mark('nofog', state.fogAs !== null);
    this.el.brushbar.hidden = !(tool.kind === 'paint' || tool.kind === 'smite');
    (this.el.brush as HTMLInputElement).value = String(state.brush);
    this.el['brush-val'].textContent = String(state.brush);
  }

  /** Reinos con los que comparte frontera: estado y botón para declarar la guerra o pedir la paz. */
  private diplomacyHtml(id: number): string {
    const rel = state.world.kingdom_relations(id);
    if (!rel.length) return '<div class="sec">Diplomacia<small>Sin reinos vecinos con frontera</small></div>';
    const rows: string[] = [];
    for (let i = 0; i < rel.length; i += 4) {
      const other = rel[i];
      const war = rel[i + 1] === 1;
      rows.push(`<div class="drow">
        ${emblem(other, 1)}
        <span class="grow-txt"><span class="nm">${kingdomName(other)}</span><small>${war ? 'En guerra' : 'En paz'} · fuerza ${fmt(rel[i + 2])}${rel[i + 3] ? ` · ${fmt(rel[i + 3])} soldados` : ''}</small></span>
        <button class="dbtn${war ? ' peace' : ''}" ${war ? `data-peace="${id}:${other}"` : `data-war="${id}:${other}"`}>${icon(war ? 'target' : 'sword', 16)}${war ? 'Paz' : 'Guerra'}</button>
      </div>`);
    }
    return `<div class="sec">Diplomacia</div>${rows.join('')}`;
  }

  /** Datos vivos: se llama unas 4 veces por segundo. */
  refresh() {
    this.el.year.textContent = `Año ${fmt(year())}`;
    this.el['faith-v'].textContent = fmt(state.world.faith());
    this.markAffordable();
    // Aviso permanente mientras haya misiles nucleares en vuelo.
    const mis = state.world.missiles_info();
    if (mis.length >= 6) {
      const secs = Math.ceil(((1 - mis[5]) * 160) / (20 * Math.max(1, state.speed)));
      this.el.nukebar.hidden = false;
      this.el.nukebar.innerHTML = `${icon('skull', 22)}<b>ALERTA NUCLEAR</b><span>misil de ${kingdomName(mis[4])} en vuelo · impacto en ${secs} s</span>`;
    } else this.el.nukebar.hidden = true;
    if (this.isOpen(this.el.military)) this.renderMilitary();
    if (this.isOpen(this.el.diplomacy)) this.renderDiplomacy();
    if (this.isOpen(this.el.gov)) this.renderGov();
    if (this.isOpen(this.el.world)) this.renderWorld();
    this.el.fogbar.hidden = state.fogAs === null;
    if (state.fogAs !== null) this.el.fogbar.innerHTML = `${icon('eye', 20)}<b>Niebla de guerra</b><span>Viendo con los ojos de ${kingdomName(state.fogAs)} · lo que no ve está oculto</span><button class="chipbtn" data-act="nofog" style="pointer-events:auto">Quitar</button>`;
    const tg = state.targeting;
    this.el.targetbar.hidden = !tg;
    if (tg) {
      const what = tg.mode === 'nuke' ? 'lanzará un misil nuclear' : tg.mode === 'war' ? 'declarará la guerra' : 'pedirá la paz';
      this.el.targetbar.innerHTML = `${icon('target', 20)}<b>Elige el objetivo</b><span>${kingdomName(tg.launcher)} ${what} · clic en un país o ciudad · Esc para cancelar</span>`;
    }
    const wi = state.world.weather_info();
    const sNames = ['Primavera', 'Verano', 'Otoño', 'Invierno'];
    const sIcons = ['sprout', 'sun', 'leaf', 'snow'];
    const sColors = ['#8fe36f', '#ffd54a', '#ff9a4a', '#bfe3ff'];
    this.el.season.innerHTML = `<span style="color:${sColors[wi[0]]}">${icon(sIcons[wi[0]], 16)}</span>${sNames[wi[0]]}${
      wi[2] ? `<b class="drought">${icon('sun', 16)}Sequía</b>` : wi[1] > 1.05 ? `<b class="rainy">${icon('water', 16)}Lluvia</b>` : ''
    }`;

    const villages = views.villages();
    const kingdoms = views.kingdoms();
    let alive = 0;
    let cities = 0;
    for (let v = 0; v < villages.length; v += VS) {
      if (villages[v + 5] !== 1) continue;
      alive++;
      if (villages[v + 4] === 2) cities++;
    }
    const rows: { id: number; pop: number; villages: number; age: number; power: number; war: boolean }[] = [];
    for (let k = 0; k < kingdoms.length; k += KS) {
      if (kingdoms[k] === 1) rows.push({ id: k / KS, pop: kingdoms[k + 1], villages: kingdoms[k + 2], age: kingdoms[k + 4], power: kingdoms[k + 5], war: kingdoms[k + 6] === 1 });
    }
    this.el['s-pop'].textContent = fmt(state.world.count());
    this.bump(this.el['s-vil'], fmt(alive));
    this.bump(this.el['s-city'], fmt(cities));
    this.bump(this.el['s-king'], fmt(rows.length));

    if (!this.editing) {
      this.renderEconomy();
      this.renderRanking();
      this.renderInspector();
      this.renderAtlas();
    }

    if (this.histFilter === 'saga') {
      if (!this.el.chronicle.hidden) this.renderSaga();
    } else if (this.chronicleDirty) {
      this.chronicleDirty = false;
      const shown = this.chronicle
        .map((c, i) => ({ c, i }))
        .filter(({ c }) => this.histFilter === 'all' || (CATS[c.cat ?? 'kingdom']?.group ?? 'realm') === this.histFilter);
      this.el['chronicle-list'].innerHTML = shown.length
        ? shown
            .map(({ c, i }) => {
              const cat = CATS[c.cat ?? 'kingdom'] ?? CATS.kingdom;
              return `<button class="ev" data-chron="${i}">
                <span class="eic" style="color:${cat.color}">${icon(cat.icon, 16)}</span>
                <span><span class="txt">${c.html}</span><small>Año ${fmt(c.year)} · ${cat.title}</small></span>
              </button>`;
            })
            .join('')
        : '<div class="empty">Nada que mostrar con este filtro.</div>';
    }
  }

  /** Crónica del mundo (viene del simulador y se guarda con la partida): época, clima, escenario y hechos. */
  private renderSaga() {
    const w = state.world;
    const n = w.chronicle_len();
    const sc = Array.from(w.scenario_info());
    const key = `${n}|${sc[0]}|${sc[1]}|${Math.round(sc[2] * 50)}|${Math.floor(w.era_info()[0])}|${Math.floor(w.climate_info()[0])}|${Math.round(w.climate_change_info()[1] * 5)}`;
    if (key === this.sagaKey) return;
    this.sagaKey = key;
    this.chronicleDirty = false;
    const era = w.era_info();
    const cl = w.climate_info();
    const scn = Array.from({ length: 9 }, (_, i) => `<button class="chip${i === sc[0] ? ' on' : ''}" data-scn="${i}">${w.scenario_name(i)}</button>`).join('');
    const status = sc[0] === 0 ? '' : sc[1] === 1 ? '<b style="color:#8ee08a">¡Cumplido!</b>' : sc[1] === 2 ? '<b style="color:#ff9d8a">Fracasado</b>' : `${Math.round(sc[2] * 100)} %`;
    const rows: string[] = [];
    const kinds = ['scroll', 'gem', 'users', 'sword', 'sword', 'sprout', 'skull', 'crown', 'star'];
    const colors = ['#cbd5e1', '#7fe3d4', '#e6c1ff', '#ff9d6b', '#ff9d6b', '#7edc6c', '#ff8a6b', '#c77dff', '#ffd166'];
    for (let i = n - 1; i >= Math.max(0, n - 250); i--) {
      const [tick, kind, ...rest] = w.chronicle_at(i).split('\t');
      const k = Math.min(8, Number(kind));
      rows.push(`<div class="ev"><span class="eic" style="color:${colors[k]}">${icon(kinds[k], 16)}</span><span><span class="txt">${rest.join(' ').replace(/</g, '&lt;')}</span><small>Año ${fmt(Math.floor(Number(tick) / 800) + 1)}</small></span></div>`);
    }
    this.el['chronicle-list'].innerHTML = `
      <div class="saga-head"><b>${w.era_name(era[0])}</b><small>${(() => {
        const cc = Array.from(w.climate_change_info());
        return `Contaminación ${cc[0].toFixed(1)} · calentamiento ${cc[1].toFixed(1)}/3${cc[2] > 0 ? ` · mar +${fmt(cc[2])} casillas` : ''}${cc[3] > 0 ? ` · ${fmt(cc[3])} bombas usadas` : ''}`;
      })()}</small><small>${cl[0] > 0 ? `${w.climate_name(cl[0])} · quedan ${fmt(Math.ceil(cl[1] / 800))} años` : w.climate_name(0)}</small></div>
      <div class="sec">Objetivo <small>${status}</small></div>
      <div class="chips">${scn}</div>
      ${rows.length ? rows.join('') : '<div class="empty">La historia aún no ha empezado.</div>'}`;
  }

  private renderInspector() {
    const box = this.el.inspector;
    const sel = state.selection;
    if (!sel) {
      this.setOpen(box, false);
      return;
    }
    let html = '';
    if (sel.kind === 'village') {
      const v = state.world.village_info(sel.id);
      if (!v.length || v[9] !== 1) {
        this.act.select(null);
        return;
      }
      const [, , kingdom, pop, houses, food, capacity, level, founded, , starving, age, power] = v;
      const stock = Array.from(v.slice(13, 18));
      const deposits = Array.from(v.slice(18, 23));
      const jobs = Array.from(v.slice(23, 27));
      const happy = v[27] ?? 70;
      const unrest = v[28] ?? 0;
      const econ = Array.from(v.slice(29, 34));
      const prices = Array.from(state.world.village_prices(sel.id));
      const idle = Math.max(0, pop - jobs[0] - jobs[1] - jobs[2] - jobs[3]);
      const kAge = state.world.kingdom_info(kingdom)[6] ?? 0;

      let next = '';
      if (age < AGE_NAMES.length - 1) {
        const c = state.world.age_cost(age + 1);
        const discount = kAge >= age + 1;
        const half = (n: number) => (discount ? Math.ceil(n / 2) : n);
        const rows = [req('Población', '#e6ebf5', pop, c[0])];
        RES.forEach((r, k) => {
          const need = half(c[k + 1]);
          if (need <= 0) return;
          const missing = stock[k] < need && deposits[k] === 0;
          rows.push(req(r.name, r.color, stock[k], need, missing ? 'Sin yacimientos en su territorio' : ''));
        });
        next = `<div class="sec">Hacia la Edad de ${AGE_NAMES[age + 1]}${discount ? '<small>su reino ya la domina: coste a la mitad</small>' : ''}</div>${rows.join('')}`;
      } else {
        next = '<div class="sec">Edad máxima alcanzada</div>';
      }

      html = `
        <header>
          ${emblem(kingdom, 2)}
          <div class="ttl"><div class="titlerow" data-name-holder><b class="nm">${villageName(sel.id)}</b><button class="pen" data-rename="v:${sel.id}" data-tip="Renombrar">${icon('pencil', 14)}</button></div><small>${LEVELS[level]} · <a data-kingdom="${kingdom}">Reino de ${kingdomName(kingdom)}</a></small></div>
          <button class="x" data-close data-tip="Cerrar (Esc)" data-side="left">${icon('x', 14)}</button>
        </header>
        <div>${agePill(age)}</div>
        ${starving ? '<div class="alert">Hambruna: la población supera lo que da la tierra.</div>' : ''}
        <div class="kv"><span>Población</span><b>${fmt(pop)}</b></div>
        <div class="kv"><span>Casas</span><b>${fmt(houses)}</b></div>
        <div class="kv"><span>Fuerza</span><b>${fmt(power)}</b></div>
        <div class="kv"><span>Fundada</span><b>Año ${fmt(founded + 1)}</b></div>
        <div class="kv"><span>Religión</span><b style="${state.world.religion_of_village(sel.id) !== state.world.religion_of_kingdom(kingdom) ? 'color:#ff9d8a' : ''}">${RELIGIONS[state.world.religion_of_village(sel.id)] ?? '—'}</b></div>
        ${(() => {
          const d = Array.from(state.world.village_dev(sel.id));
          if (!d.length) return '';
          const cult = d[0] >= 0 ? state.world.culture_name(d[0]) : '—';
          return `<div class="kv"><span>Cultura</span><b>${cult}${d[1] > 0.02 ? ` · asimila ${Math.round(d[1] * 100)} %` : ''}</b></div>${d[2] > 0 ? `<div class="kv"><span>Murallas</span><b>Nivel ${d[2]}</b></div>` : ''}`;
        })()}
        ${(() => {
          const c = Array.from(state.world.village_classes(sel.id));
          if (!c.length) return '';
          const pct = (x: number) => `${(x * 100).toFixed(1)} %`;
          return `<div class="chips"><span class="chip">Nobles<b>${pct(c[0])}</b></span><span class="chip">Clero<b>${pct(c[1])}</b></span><span class="chip">Mercaderes<b>${pct(c[2])}</b></span><span class="chip">Campesinos<b>${pct(c[3])}</b></span></div>`;
        })()}
        ${bar('Capacidad', pop, capacity, pop > capacity ? 'warn' : 'ok')}
        ${bar('Comida', food, capacity * 3 + 20, food < capacity * 0.3 ? 'warn' : 'food')}
        ${bar('Contento', happy, 100, happy < 35 ? 'warn' : 'ok')}
        ${(v[34] ?? 0) === 1 ? '<div class="alert">Epidemia: la peste está matando a la población.</div>' : ''}
        ${unrest === 2 ? '<div class="alert">Disturbios: puede intentar independizarse.</div>' : unrest === 1 ? '<div class="alert">Protestas: la población está descontenta.</div>' : ''}
        <div class="sec">Oficios</div>
        <div class="chips">
          <span class="chip">Leñadores<b>${fmt(jobs[0])}</b></span>
          <span class="chip">Mineros<b>${fmt(jobs[1])}</b></span>
          <span class="chip">Granjeros<b>${fmt(jobs[2])}</b></span>
          ${jobs[3] ? `<span class="chip">Soldados<b>${fmt(jobs[3])}</b></span>` : ''}
          <span class="chip">Vecinos<b>${fmt(idle)}</b></span>
        </div>
        <div class="sec">Almacén</div>
        <div class="chips">${RES.map((r, k) => `<span class="chip"><i class="sw" style="background:${r.color}"></i>${r.name}<b>${fmt(stock[k])}</b></span>`).join('')}</div>
        <div class="sec">Economía</div>
        <div class="kv"><span>Riqueza</span><b>${fmt(econ[0] ?? 0)}</b></div>
        <div class="kv"><span>Comercio (compra / vende)</span><b>${fmt(econ[3] ?? 0)} / ${fmt(econ[4] ?? 0)}</b></div>
        <div class="kv"><span>Herramientas y armas</span><b>${fmt(econ[1] ?? 0)} / ${fmt(econ[2] ?? 0)}</b></div>
        <div class="chips">${GOODS.map((n, g) => {
          const p = prices[g] ?? BASE_PRICE[g];
          const tone = p > BASE_PRICE[g] * 1.25 ? 'color:#ff9d8a' : p < BASE_PRICE[g] * 0.8 ? 'color:#8ee08a' : '';
          return `<span class="chip">${n}<b style="${tone}">${p.toFixed(1)}</b></span>`;
        }).join('')}</div>
        ${next}`;
    } else {
      const k = state.world.kingdom_info(sel.id);
      if (!k.length || k[0] !== 1) {
        this.act.select(null);
        return;
      }
      const [, pop, count, capital, founded, cities, age, power, happyAvg] = k;
      const cap = capital >= 0 ? state.world.village_info(capital) : [];
      html = `
        <header>
          ${emblem(sel.id, 2)}
          <div class="ttl"><div class="titlerow" data-name-holder><b>Reino de <span class="nm">${kingdomName(sel.id)}</span></b><button class="pen" data-rename="k:${sel.id}" data-tip="Renombrar">${icon('pencil', 14)}</button></div><small>Fundado el año ${fmt(founded + 1)}</small></div>
          <button class="x" data-close data-tip="Cerrar (Esc)" data-side="left">${icon('x', 14)}</button>
        </header>
        <div>${agePill(age)}</div>
        <div class="kv"><span>Fuerza</span><b>${fmt(power)}</b></div>
        <div class="kv"><span>Población</span><b>${fmt(pop)}</b></div>
        <div class="kv"><span>Contento medio</span><b>${fmt(happyAvg ?? 70)}</b></div>
        <div class="kv"><span>Gobernante</span><b>${state.world.kingdom_leader(sel.id)}</b></div>
        <div class="kv"><span>Apoyo al gobernante</span><b>${fmt(state.world.kingdom_leader_info(sel.id)[4] ?? 70)}</b></div>
        ${(() => {
          const un = Array.from(state.world.kingdom_unrest(sel.id));
          return `${bar('Malestar popular', un[0] ?? 0, 100, (un[0] ?? 0) > 60 ? 'warn' : 'ok')}${un[1] === 1 ? '<div class="alert">En bancarrota: sin ejército ni crédito.</div>' : ''}`;
        })()}
        ${(() => {
          const wr = Array.from(state.world.kingdom_war(sel.id));
          if (wr[3] !== 1) return '';
          const names = ['Defensiva', 'Frontal', 'Ofensiva relámpago', 'Golpe a la capital', 'Guerrilla'];
          const tg = wr[1] >= 0 ? ` · objetivo <a data-village="${wr[1]}">${villageName(wr[1])}</a>` : '';
          return `<div class="kv"><span>Estrategia</span><b>${names[wr[0]] ?? 'Frontal'}${tg}</b></div>${bar('Moral del ejército', wr[2], 100, wr[2] < 25 ? 'warn' : 'ok')}`;
        })()}
        ${(() => {
          const d = Array.from(state.world.kingdom_dev(sel.id));
          if (!d.length) return '';
          const lv = (i: number) => Math.floor(d[i]);
          const rows = TECHS.map((t, i) => bar(`${t.name}${lv(i) ? ` · ${t.lvls[lv(i) - 1]}` : ''}`, d[i], 5, 'ok')).join('');
          const cult = d[7] >= 0 ? state.world.culture_name(d[7]) : '—';
          return `<div class="sec">Desarrollo</div>${rows}<div class="kv"><span>Cultura y lengua</span><b>${cult}</b></div><div class="kv"><span>Red de espías</span><b>${fmt(d[5])}</b></div><div class="kv"><span>Flota</span><b>${fmt(d[6])}</b></div>${d[8] === 1 ? '<div class="alert">Cuarentena: fronteras cerradas por la epidemia.</div>' : ''}${d[9] === 1 ? '<div class="alert">Bloqueo naval: sus puertos están cercados.</div>' : ''}`;
        })()}
        ${(() => {
          const ar = Array.from(state.world.kingdom_army(sel.id));
          const w2 = Array.from(state.world.kingdom_war2(sel.id));
          if (!ar.length) return '';
          const gen = state.world.kingdom_general(sel.id);
          const units = ['Infantería', 'Arqueros', 'Caballería', 'Artillería', 'Blindados'].map((n, i) => `<span class="chip">${n}<b>${fmt(i < 4 ? ar[i] : ar[7] ?? 0)}</b></span>`).join('');
          const traitN = ['audaz', 'cauto', 'estratega', 'carismático'];
          const laws = [(w2[3] & 1) !== 0 ? 'Convención de guerra' : '', (w2[3] & 2) !== 0 ? 'Tratado nuclear' : ''].filter(Boolean).join(' · ');
          return `<div class="sec">Ejército</div><div class="chips">${units}</div>
            ${bar('Suministros', ar[4], 100, ar[4] < 25 ? 'warn' : 'ok')}
            ${gen ? `<div class="kv"><span>General</span><b>${gen} · ${traitN[ar[5]] ?? ''} · ${fmt(ar[6])} victorias</b></div>` : ''}
            ${w2[4] >= 1 ? `<div class="kv"><span>Fuerza aérea</span><b>${fmt(w2[0])}</b></div>` : ''}
            ${w2[5] >= 1 ? `<div class="kv"><span>Bombas atómicas</span><b>${fmt(w2[1])}</b></div>` : ''}
            ${w2[2] > 3 ? bar('Mala fama', w2[2], 100, w2[2] > 50 ? 'warn' : 'food') : ''}
            ${laws ? `<div class="kv"><span>Leyes de guerra</span><b>${laws}</b></div>` : ''}
            ${w2[6] > 0 ? `<div class="kv"><span>Pactos de no agresión</span><b>${fmt(w2[6])}</b></div>` : ''}
            ${w2[5] >= 1 ? `<button class="wide nukebtn" data-nuke="${sel.id}">${icon('skull', 16)}Lanzar misil nuclear…</button>` : `<div class="kv"><span>Energía atómica</span><b>sin tecnología (hace falta nivel 1)</b></div>`}`;
        })()}
        ${(() => {
          const dy = state.world.kingdom_dynasty(sel.id).split('\t');
          const lin = state.world.kingdom_lineage(sel.id);
          if (!dy[0]) return '';
          const heir = dy[1] ? `<div class="kv"><span>Heredero</span><b>${dy[1]} · ${['guerrero', 'sabio', 'comerciante', 'piadoso', 'tirano', 'justo'][Number(dy[2])] ?? ''}</b></div>` : '';
          const tree = lin ? `<div class="lineage">${lin.split('\n').map((l) => `<span>${l}</span>`).join('<i>↓</i>')}</div>` : '';
          return `<div class="sec">${dy[0]}</div>${heir}${tree}`;
        })()}
        ${(() => {
          const lx = Array.from(state.world.kingdom_luxury(sel.id));
          if (!lx.length) return '';
          const co = state.world.kingdom_company(sel.id);
          const items = [0, 1, 2, 3].map((g) => `<span class="chip">${state.world.luxury_name(g)}${(lx[8] & (1 << g)) !== 0 ? ' ★' : ''}<b>${fmt(lx[g])}</b></span>`).join('');
          const uni = state.world.kingdom_universities(sel.id);
          return `<div class="sec">Lujo y comercio</div><div class="chips">${items}</div>${co ? `<div class="kv"><span>Compañía</span><b>${co}</b></div>` : ''}${lx[10] === 1 ? '<div class="kv"><span>Seguro</span><b>Asegurado</b></div>' : ''}${uni ? `<div class="kv"><span>Universidades</span><b>${uni}</b></div>` : ''}`;
        })()}
        ${(() => {
          const sp = Array.from(state.world.kingdom_space(sel.id));
          const po = Array.from(state.world.kingdom_politics(sel.id));
          if (!sp.length) return '';
          const sats = sp[1] + sp[2] + sp[3];
          const space = sp[0] >= 1 || sats > 0 || sp[5] > 0 ? `<div class="sec">Espacio y misiles</div>
            <div class="chips"><span class="chip">Reconocimiento<b>${fmt(sp[1])}</b></span><span class="chip">Alerta<b>${fmt(sp[2])}</b></span><span class="chip">Comunicaciones<b>${fmt(sp[3])}</b></span></div>
            ${sp[4] > 0 ? bar('Escudo antimisil', sp[4] * 100, 100, 'ok') : ''}
            ${sp[5] > 0 ? `<div class="kv"><span>Silos de misiles</span><b>${fmt(sp[5])}</b></div>` : ''}
            <button class="wide" data-fog="${sel.id}">${icon('eye', 16)}Ver con sus ojos (niebla de guerra)</button>` : '';
          const gov = po.length ? `<div class="kv"><span>Gobierno</span><b>${po[0] === 1 ? 'República' : 'Monarquía'}</b></div>${po[0] === 1 ? `<div class="chips">${[0, 1, 2].map((p) => `<span class="chip">${state.world.party_name(p)}<b>${Math.round(po[1 + p] * 100)}</b></span>`).join('')}</div><div class="kv"><span>Últimas elecciones</span><b>hace ${fmt(po[4])} años</b></div>` : ''}` : '';
          return gov + space;
        })()}
        <div class="kv"><span>Religión oficial</span><b>${RELIGIONS[state.world.religion_of_kingdom(sel.id)] ?? '—'}${(() => {
          const r = state.world.religion_of_kingdom(sel.id);
          return r >= 0 ? ` · dogma ${state.world.dogma_name(r).toLowerCase()}` : '';
        })()}</b></div>
        ${(() => {
          const en = Array.from(state.world.kingdom_energy(sel.id));
          const cab = state.world.kingdom_cabinet(sel.id).split('\n').filter(Boolean);
          const e = en.length ? `<div class="sec">Energía</div><div class="chips"><span class="chip">Carbón<b>${fmt(en[2])}</b></span><span class="chip">Petróleo<b>${fmt(en[3])}</b></span><span class="chip">Renovables<b>${fmt(en[4])}</b></span></div>${bar('Oferta frente a demanda', en[1], Math.max(en[0], 1), en[5] ? 'warn' : 'ok')}${en[5] ? '<div class="alert">Crisis energética.</div>' : ''}` : '';
          const c = cab.length
            ? `<div class="sec">Gabinete</div>${cab
                .map((l) => {
                  const [r, n, lo] = l.split('\t');
                  return `<div class="kv"><span>${r}</span><b>${n} · lealtad ${Math.round(Number(lo) * 100)} %</b></div>`;
                })
                .join('')}`
            : '';
          return e + c;
        })()}
        <button class="wide" data-govern="${sel.id}">${icon('crown', 16)}Gobernar este reino</button>
        <div class="kv"><span>Poblados</span><b>${fmt(count)}</b></div>
        <div class="kv"><span>Ciudades</span><b>${fmt(cities)}</b></div>
        ${capital >= 0 ? `<div class="kv"><span>Capital</span><b><a data-village="${capital}">${villageName(capital)}</a></b></div>` : ''}
        ${cap.length ? `<button class="wide" data-goto="${cap[0]},${cap[1]}">${icon('target', 16)}Ir a la capital</button>` : ''}
        ${this.diplomacyHtml(sel.id)}`;
    }
    this.setOpen(box, true);
    box.innerHTML = html;
  }
}
