// Sonidos de la venta (04-guia-ui-ux.md): se generan con Web Audio, sin
// archivos ni internet. El volumen viene de Configuración (0 a 100).

let context: AudioContext | null = null;
let volume = 70;

export function setVolume(value: number) {
  volume = Math.min(100, Math.max(0, value));
}

function tone(frequency: number, ms: number, delay = 0) {
  if (volume <= 0) return;
  try {
    context ??= new AudioContext();
    const oscillator = context.createOscillator();
    const gain = context.createGain();
    oscillator.type = "square";
    oscillator.frequency.value = frequency;
    gain.gain.value = 0.14 * (volume / 100);
    oscillator.connect(gain);
    gain.connect(context.destination);
    const start = context.currentTime + delay;
    oscillator.start(start);
    oscillator.stop(start + ms / 1000);
  } catch {
    // Sin sonido no pasa nada: la venta sigue.
  }
}

export const sound = {
  /** Bip corto: producto escaneado. */
  ok: () => tone(1400, 90),
  /** Más grave: código no registrado o algo que no se pudo hacer. */
  bad: () => {
    tone(220, 180);
    tone(180, 260, 0.2);
  },
  /** Venta terminada. */
  done: () => {
    tone(880, 120);
    tone(1175, 120, 0.13);
    tone(1568, 220, 0.26);
  },
};
