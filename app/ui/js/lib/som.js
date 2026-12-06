// Som do Foco: tons e sinos feitos na hora (Web Audio), sem arquivos. Liga/desliga em "foco-som".
import { local } from "./base.js";

let audio;
export const somLigado = () => local.ler("foco-som", true);
export function tom(f0, f1 = f0, dur = 1.2, vol = 0.12) {
  if (!somLigado()) return;
  try {
    audio ||= new AudioContext();
    if (audio.state === "suspended") audio.resume();
    const t = audio.currentTime, o = audio.createOscillator(), g = audio.createGain();
    o.type = "sine";
    o.frequency.setValueAtTime(f0, t);
    if (f1 !== f0) o.frequency.exponentialRampToValueAtTime(f1, t + dur * 0.85);
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(vol, t + 0.05);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    o.connect(g).connect(audio.destination);
    o.start(t); o.stop(t + dur + 0.05);
  } catch { /* sem áudio: tudo bem */ }
}
export const sino = (f = 660, dur = 1.8) => tom(f, f, dur, 0.2);
/** Três notas subindo: bloco concluído. */
export function fanfarra() {
  tom(523, 523, 0.5, 0.12);
  setTimeout(() => tom(659, 659, 0.5, 0.12), 180);
  setTimeout(() => tom(784, 784, 1.4, 0.14), 360);
}
