// Monte Carlo fora da tela: a previsão e o valor do ponto rodam aqui, sem travar o treino.
import { prever, valorDoPonto } from "./motor/previsao.js";

self.onmessage = (e) => {
  const { id, E, proj, n } = e.data;
  try {
    const t0 = performance.now();
    const hoje = prever(E, { n: n || 4000, semente: 7 });
    const dia = proj ? prever(E, { n: n || 4000, semente: 7, ajuste: proj.ajuste, sdExtra: proj.sdExtra }) : null;
    const valor = valorDoPonto(E, { n: 8000, semente: 11, ajuste: proj?.ajuste, sdExtra: proj?.sdExtra || 0 });
    self.postMessage({ id, ok: { hoje, dia, valor: valor.porDisc, ms: performance.now() - t0 } });
  } catch (err) {
    self.postMessage({ id, erro: String(err?.stack || err) });
  }
};
