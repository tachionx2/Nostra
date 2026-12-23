const api = globalThis.browser ?? chrome; // stesso codice per Firefox, Chrome ed Edge

document.getElementById("conta").addEventListener("click", async () => {
  const esito = document.getElementById("esito");
  try {
    const [scheda] = await api.tabs.query({ active: true, currentWindow: true });
    const [r] = await api.scripting.executeScript({ target: { tabId: scheda.id }, func: () => document.body.innerText.trim().split(/\s+/).length });
    esito.textContent = r.result + " parole";
  } catch {
    esito.textContent = "Questa pagina non si può leggere.";
  }
});
