/** Tutorial de arranque: una tarjeta que va señalando las partes de la interfaz, una a una. */
const STEPS: { sel: string | null; title: string; text: string }[] = [
  { sel: null, title: 'Bienvenido a Numen', text: 'Eres un dios que mira cómo nacen, crecen y caen los reinos. Esta guía rápida te enseña lo básico; puedes saltarla cuando quieras.' },
  { sel: '#toolbar', title: 'Tus herramientas', text: 'Abajo eliges qué hacer. «Vida» crea gente: una tribu funda un reino. «Terreno» moldea el mundo. «Poderes» gasta fe en milagros y castigos.' },
  { sel: '#speeds', title: 'El tiempo', text: 'Pausa con Espacio y cambia la velocidad aquí. El mundo es lento a propósito: las civilizaciones crecen despacio.' },
  { sel: '#actions', title: 'Tus ventanas', text: 'Atlas, Historial, Economía, Gobierno, Militar, Diplomacia y Ranking. Pasa el ratón por cada icono para ver qué hace.' },
  { sel: null, title: 'Clic derecho', text: 'Haz clic derecho sobre un reino o una aldea para abrir su menú: ver su economía, su ejército, declarar guerras o gobernarlo tú mismo.' },
  { sel: '#stats', title: 'El mundo en cifras', text: 'Población, poblados, ciudades y reinos. Con el tiempo aparecerán edades, tecnología, guerras, bombas y hasta satélites.' },
  { sel: null, title: 'Todo listo', text: 'Crea una tribu, acelera el tiempo y observa. En el menú tienes el modo espectador (V), los escenarios y las semillas para repetir un mundo.' },
];

export class Tutorial {
  private card: HTMLDivElement | null = null;
  private i = 0;
  private ring: HTMLDivElement | null = null;

  /** Arranca el tutorial si es la primera vez en este navegador. */
  maybeStart() {
    try {
      if (localStorage.getItem('numen.tutorial') === '1') return;
    } catch {
      return;
    }
    this.start();
  }

  start() {
    this.i = 0;
    this.card = document.createElement('div');
    this.card.id = 'tutorial';
    this.card.className = 'panel';
    this.ring = document.createElement('div');
    this.ring.id = 'tutorial-ring';
    document.body.append(this.ring, this.card);
    this.card.addEventListener('pointerup', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLElement>('[data-tut]');
      if (!b) return;
      if (b.dataset.tut === 'skip') this.finish();
      else if (++this.i >= STEPS.length) this.finish();
      else this.show();
    });
    this.show();
  }

  private show() {
    const s = STEPS[this.i];
    const card = this.card!;
    card.innerHTML = `<b>${s.title}</b><p>${s.text}</p><div class="tut-row"><button class="chipbtn" data-tut="skip">Saltar</button><span>${this.i + 1} / ${STEPS.length}</span><button class="chipbtn on" data-tut="next">${this.i === STEPS.length - 1 ? 'Empezar' : 'Siguiente'}</button></div>`;
    const target = s.sel ? document.querySelector<HTMLElement>(s.sel) : null;
    const ring = this.ring!;
    if (target && !target.hidden) {
      const r = target.getBoundingClientRect();
      ring.style.display = 'block';
      ring.style.left = `${r.left - 6}px`;
      ring.style.top = `${r.top - 6}px`;
      ring.style.width = `${r.width + 12}px`;
      ring.style.height = `${r.height + 12}px`;
      const below = r.top < innerHeight / 2;
      card.style.left = `${Math.max(10, Math.min(r.left, innerWidth - 330))}px`;
      card.style.top = `${below ? r.bottom + 16 : Math.max(10, r.top - card.offsetHeight - 16)}px`;
    } else {
      ring.style.display = 'none';
      card.style.left = `${innerWidth / 2 - 160}px`;
      card.style.top = `${innerHeight / 2 - 90}px`;
    }
  }

  private finish() {
    try {
      localStorage.setItem('numen.tutorial', '1');
    } catch {
      // sin almacenamiento
    }
    this.card?.remove();
    this.ring?.remove();
    this.card = null;
    this.ring = null;
  }
}
