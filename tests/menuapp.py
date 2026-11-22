"""A tiny app with a real Windows menu bar (Tk menus are native Win32 menus): a stand-in for
Notepad where it doesn't exist (Windows Sandbox). usage: python menuapp.py [title]"""
import sys, tkinter as tk

r = tk.Tk(); r.title(sys.argv[1] if len(sys.argv) > 1 else "KG Menu App"); r.geometry("900x600+200+150")
bar = tk.Menu(r)
for name, items in {
    "File": [("New", "Ctrl+N"), ("Open...", "Ctrl+O"), ("Save", "Ctrl+S"), ("Print...", "Ctrl+P")],
    "Edit": [("Undo", "Ctrl+Z"), ("Find...", "Ctrl+F"), ("Replace...", "Ctrl+H"), ("Go To...", "Ctrl+G")],
    "View": [("Zoom In", "Ctrl+Plus"), ("Zoom Out", "Ctrl+Minus"), ("Status Bar", "Alt+S")],
}.items():
    m = tk.Menu(bar, tearoff=0)
    for label, acc in items:
        m.add_command(label=label, accelerator=acc)
    bar.add_cascade(label=name, menu=m)
r.config(menu=bar)
tk.Text(r).pack(fill="both", expand=True)
r.mainloop()
