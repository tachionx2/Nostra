"""@NOME@: finestra di partenza, solo con la libreria standard di Python."""
import sys
import tkinter as tk
from tkinter import ttk


class Finestra(tk.Tk):
    def __init__(self):
        super().__init__()
        self.title("@NOME@")
        self.geometry("480x280")
        self.conta = tk.IntVar(value=0)
        q = ttk.Frame(self, padding=24)
        q.pack(expand=True)
        ttk.Label(q, text="@NOME@", font=("Segoe UI", 20)).pack(pady=8)
        ttk.Label(q, textvariable=self.conta, font=("Segoe UI", 32)).pack()
        ttk.Button(q, text="Conta", command=lambda: self.conta.set(self.conta.get() + 1)).pack(pady=12)


if __name__ == "__main__":
    f = Finestra()
    if "--prova" in sys.argv:  # controllo automatico: si apre e si chiude da sola
        f.after(500, f.destroy)
    f.mainloop()
    print("chiuso")
