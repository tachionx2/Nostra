const { app, BrowserWindow, shell } = require("electron");

function apri() {
  const f = new BrowserWindow({ width: 1000, height: 700, autoHideMenuBar: true, webPreferences: { contextIsolation: true, sandbox: true, nodeIntegration: false } });
  // I link esterni si aprono nel browser, non dentro l'app.
  f.webContents.setWindowOpenHandler(({ url }) => { if (/^https:/.test(url)) shell.openExternal(url); return { action: "deny" }; });
  f.loadFile("index.html");
  if (process.argv.includes("--prova")) f.webContents.once("did-finish-load", () => { console.log("pagina caricata"); app.quit(); });
}
app.whenReady().then(apri);
app.on("window-all-closed", () => app.quit());
