"""Yio desktop resource packer. Configuration and builds go through the installed CLI."""
import argparse
import json
import os
import queue
import shutil
import subprocess
import sys
import tempfile
import threading
import tkinter as tk
import webbrowser
from pathlib import Path
from tkinter import filedialog, messagebox, simpledialog, ttk


def packaged_version():
    if getattr(sys, "frozen", False):
        return (Path(sys._MEIPASS) / "packer-version.txt").read_text().strip()
    import tomllib
    with (Path(__file__).resolve().parents[2] / "Cargo.toml").open("rb") as f:
        return tomllib.load(f)["workspace"]["package"]["version"]


def cli_call(cli, root, *args):
    command = [str(cli), "--json"]
    if root:
        command.extend(["--root", str(root)])
    proc = subprocess.run(command + list(map(str, args)), capture_output=True, encoding="utf-8",
                          errors="replace", creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    try:
        result = json.loads(proc.stdout)
    except ValueError:
        result = {"error": proc.stderr.strip() or proc.stdout.strip() or f"CLI exit {proc.returncode}"}
    return proc.returncode, result


class ImageSource(simpledialog.Dialog):
    def body(self, parent):
        ttk.Label(parent, text="PNG 源文件").grid(row=0, column=0, sticky="w")
        self.path = tk.StringVar()
        entry = ttk.Entry(parent, textvariable=self.path, width=52)
        entry.grid(row=1, column=0, padx=(0, 6))
        def browse():
            path = filedialog.askopenfilename(parent=self, filetypes=[("PNG", "*.png")])
            if path: self.path.set(path)
        ttk.Button(parent, text="浏览…", command=browse).grid(row=1, column=1)
        return entry

    def validate(self):
        path = Path(self.path.get()).expanduser()
        if path.is_file() and path.suffix.lower()==".png":
            self.result = path.resolve()
            return True
        messagebox.showerror("源文件", "请选择存在的 PNG 文件。", parent=self)
        return False


class Packer:
    def __init__(self, window, cli, state, log_file=None):
        self.window, self.cli, self.state, self.log_file = window, cli, state, log_file
        self.game = self.ui = None
        self.busy = False
        self.results = queue.SimpleQueue()
        self.status = tk.StringVar(value="请选择 Godot 工作区")
        self.folders, self.values, self.tables, self.forms, self.rows = {}, {}, {}, {}, {}
        try:
            self.recent = json.loads(state.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            self.recent = []
        self.recent = [x for x in self.recent if isinstance(x, str) and Path(x).is_dir()]
        window.title("Yio 资源打包器")
        window.geometry("900x650")
        window.minsize(720, 560)
        frame = ttk.Frame(window, padding=12)
        frame.pack(fill="both", expand=True)
        toolbar = ttk.Frame(frame)
        toolbar.pack(fill="x", pady=(0, 10))
        self.recent_box = ttk.Combobox(toolbar, values=self.recent, state="readonly")
        self.recent_box.pack(side="left", fill="x", expand=True)
        self.recent_box.bind("<<ComboboxSelected>>", lambda _: self.open(self.recent_box.get()))
        for label, action in [("新建", lambda: self.choose(True)), ("打开", self.choose),
                              ("刷新", self.refresh), ("预览", self.preview), ("构建", self.build)]:
            ttk.Button(toolbar, text=label, command=action, width=6).pack(side="left", padx=(5, 0))
        self.tabs = ttk.Notebook(frame)
        self.tabs.pack(fill="both", expand=True)
        for key, label in [("design", "设计"), ("package", "包与页面"), ("atlas", "图集"),
                           ("font", "字体"), ("images", "图片"), ("log", "构建日志")]:
            page = ttk.Frame(self.tabs, padding=12)
            self.tabs.add(page, text=label)
            self.folders[key] = page
        self.form("design", [("w", "设计宽度"), ("h", "设计高度"), ("mode", "适配模式")])
        self.grid_table("package", ("包名", "页面数"))
        self.form("package", [("name", "包名"), ("dirs", "源目录，每行一个")])
        self.grid_table("atlas", ("图集名", "目录", "页长", "间距", "独占"))
        self.form("atlas", [("name", "图集名"), ("dirs", "图片目录，每行一个"), ("size", "页长"),
                            ("padding", "间距"), ("standalone", "独占页")])
        self.grid_table("font", ("字体族", "文件", "默认", "回退"))
        self.form("font", [("family", "字体族"), ("file", "字库路径"), ("default", "默认字体"), ("fallback", "回退字体")])
        self.grid_table("images", ("图片路径",))
        self.thumbnail = ttk.Label(self.folders["images"])
        self.thumbnail.pack(side="right", padx=12)
        ttk.Button(self.folders["images"], text="导入到图集", command=self.import_image).pack(anchor="w", pady=5)
        self.grid_table("log", ("源文件", "行", "列", "结果"), height=15)
        self.tables["log"].bind("<Double-1>", self.locate)
        self.tables["package"].bind("<Double-1>", self.show_pages)
        ttk.Label(frame, textvariable=self.status, anchor="w").pack(fill="x", pady=(9, 0))
        for key, action in [("<Control-o>", self.choose), ("<Control-b>", self.build),
                            ("<F5>", self.refresh), ("<Control-d>", self.focus_design),
                            ("<Control-i>", self.import_image), ("<Control-s>", self.save_tab)]:
            window.bind(key, lambda _, action=action: action())
        window.after(80, self.poll)

    def grid_table(self, key, columns, height=6):
        box = ttk.Frame(self.folders[key])
        box.pack(fill="both", expand=True)
        tree = ttk.Treeview(box, show="headings", columns=columns, height=height, selectmode="browse")
        tree.pack(side="left", fill="both", expand=True)
        scroll = ttk.Scrollbar(box, orient="vertical", command=tree.yview)
        scroll.pack(side="right", fill="y")
        tree.configure(yscrollcommand=scroll.set)
        for col in columns:
            tree.heading(col, text=col)
            tree.column(col, width=50 if col in ("行", "列") else 140, minwidth=38)
        tree.bind("<<TreeviewSelect>>", lambda _: self.select(key))
        self.tables[key] = tree

    def form(self, key, fields):
        box = self.forms[key] = ttk.Frame(self.folders[key])
        box.pack(fill="x", pady=6)
        box.columnconfigure(1, weight=1)
        self.values[key] = {}
        for i, (name, label) in enumerate(fields):
            ttk.Label(box, text=label).grid(row=i, column=0, sticky="w", padx=(0,12), pady=3)
            if name == "dirs":
                entry = tk.Text(box, height=2, width=28, wrap="none")
            elif name in ("standalone", "default", "fallback"):
                var = tk.BooleanVar()
                entry = ttk.Checkbutton(box, variable=var)
                entry.variable = var
            elif name == "mode":
                entry = ttk.Combobox(box, values=["letterbox", "fit-width", "fit-height"], state="readonly")
            else:
                entry = ttk.Entry(box)
            self.values[key][name] = entry
            entry.grid(row=i, column=1, sticky="ew")
        actions = ttk.Frame(box)
        actions.grid(row=len(fields), column=1, sticky="w", pady=(8,0))
        ttk.Button(actions, text="保存", command=lambda: self.save(key)).pack(side="left")
        if key != "design":
            ttk.Button(actions, text="取消注册", command=lambda: self.remove(key)).pack(side="left", padx=5)
        if key == "package":
            ttk.Button(actions, text="新建包", command=self.new_package).pack(side="left")
        if key == "font":
            ttk.Button(actions, text="选择字库", command=self.browse_font).pack(side="left")

    def focus_design(self):
        self.tabs.select(self.folders["design"])
        first = self.values["design"]["w"]
        first.focus_set()
        first.selection_range(0, "end")

    def save_tab(self):
        for key in self.values:
            if str(self.folders[key]) == self.tabs.select():
                self.save(key)
                break

    def fill(self, key, data):
        for name, entry in self.values[key].items():
            value = data.get(name, "")
            if isinstance(entry, ttk.Checkbutton):
                entry.variable.set(bool(value))
            elif isinstance(entry, tk.Text):
                entry.delete("1.0", "end")
                entry.insert("1.0", "\n".join(value))
            elif isinstance(entry, ttk.Combobox):
                entry.set(value)
            else:
                entry.delete(0, "end")
                entry.insert(0, str(value))

    def read(self, key):
        data = {}
        for name, entry in self.values[key].items():
            if isinstance(entry, ttk.Checkbutton):
                data[name] = entry.variable.get()
            elif isinstance(entry, tk.Text):
                data[name] = entry.get("1.0", "end").strip().splitlines()
            else:
                data[name] = entry.get().strip()
        return data

    def run(self, *args, root=None):
        try:
            code, result = cli_call(self.cli, root or self.game, *args)
        except OSError as err:
            code, result = 2, {"error": str(err)}
        if code:
            self.report(args[0], code, result)
            return None
        return result

    def choose(self, create=False):
        folder = filedialog.askdirectory(title="选择 Godot 游戏目录" if create else "打开工作区")
        if not folder:
            return
        path = Path(folder)
        if create:
            project = path / "project.godot"
            if not project.exists():
                with project.open("x", encoding="utf-8") as f:
                    f.write('config_version=5\n[application]\nconfig/name="YioGame"\n[rendering]\nrenderer/rendering_method="gl_compatibility"\n')
            if self.run("init", folder, root=path) is None:
                return
        self.open(path)

    def open(self, folder):
        if self.busy: return
        info = self.run("list", root=folder)
        if info is None: return
        self.game = Path(info["workspace"]["game"])
        self.ui = Path(info["workspace"]["ui"])
        self.window.title(f"Yio 资源打包器 · {self.game.name}")
        name = str(self.game)
        self.recent = ([name] + [x for x in self.recent if x != name])[:12]
        self.state.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile(dir=self.state.parent, delete=False, mode="w", encoding="utf-8") as f:
            json.dump(self.recent, f, ensure_ascii=False)
        os.replace(f.name, self.state)
        self.recent_box.configure(values=self.recent)
        self.recent_box.set(name)
        self.refresh(info)

    def table(self, key, records, fields):
        self.rows[key] = records
        tree = self.tables[key]
        tree.delete(*tree.get_children())
        for i, record in enumerate(records):
            values = [record.get(k, "") for k in fields]
            tree.insert("", "end", iid=str(i), values=[" · ".join(v) if isinstance(v, list) else v for v in values])

    def refresh(self, info=None):
        if not self.game or self.busy: return
        info = info or self.run("list")
        if info is None: return
        self.fill("design", dict(info["design"], mode=info["match_mode"]))
        self.table("package", info["packages"], ["name", "pages"])
        atlas, font = self.run("atlas", "list"), self.run("font", "list")
        if atlas is None or font is None: return
        atlases = [dict(a, size=a["max_size"]) for a in atlas["atlases"]]
        self.table("atlas", atlases, ["name", "dirs", "size", "padding", "standalone"])
        self.table("font", font["fonts"], ["family", "file", "default", "fallback"])
        paths = sorted({str(p.relative_to(self.ui)) for a in atlases for d in a["dirs"]
                        for p in (self.ui / d).rglob("*.png") if p.is_file()})
        self.table("images", [{"file": p} for p in paths], ["file"])
        self.status.set(f"{self.game.name}  ·  {len(info['packages'])} 个包，{len(paths)} 张图片")

    def selected(self, key):
        ids = self.tables[key].selection()
        return self.rows[key][int(ids[0])] if ids else None

    def select(self, key):
        record = self.selected(key)
        if record is None: return
        if key == "package":
            record = self.run("show", record["name"])
            if record is None: return
        if key in self.values:
            self.fill(key, record)
        if key == "images":
            try:
                thumb = tk.PhotoImage(file=self.ui / record["file"])
                thumb = thumb.subsample(max(1, (max(thumb.width(), thumb.height()) + 159) // 160))
                self.thumbnail.configure(image=thumb)
                self.thumbnail.image = thumb
            except tk.TclError as err:
                self.status.set(str(err))

    def save(self, key):
        if not self.game or self.busy: return
        v = self.read(key)
        if key == "design":
            args = ["design", v["w"], v["h"], v["mode"]]
        elif key == "font":
            args = ["font", "set", v["family"], v["file"]] + ["--"+k for k in ("default", "fallback") if v[k]]
        else:
            args = [key, "set", v["name"]] + [item for d in v["dirs"] for item in ("--dir", d)]
            if key == "atlas":
                args += ["--size", v["size"], "--padding", v["padding"]]
                if v["standalone"]: args.append("--standalone")
        if self.run(*args) is not None: self.refresh()

    def remove(self, key):
        if not self.game or self.busy: return
        record = self.selected(key)
        if record and messagebox.askyesno("取消注册", "从配置移除此项？源文件会保留。"):
            if self.run(key, "remove", record["family" if key=="font" else "name"]) is not None: self.refresh()

    def browse_font(self):
        if self.ui:
            file = filedialog.askopenfilename(initialdir=self.ui, filetypes=[("字体", "*.ttf *.otf")])
            if file:
                try: value = Path(file).relative_to(self.ui).as_posix()
                except ValueError:
                    self.status.set("请选择 UI 源目录里的字库"); return
                self.fill("font", dict(self.read("font"), file=value))

    def new_package(self):
        if self.game and not self.busy:
            name = simpledialog.askstring("新建包", "包名")
            if name and self.run("new", name) is not None: self.refresh()

    def show_pages(self, _):
        record = self.selected("package")
        if record:
            details = self.run("show", record["name"])
            if details:
                self.report("页面", 0, {"diagnostics":[{"file":p, "line":1, "column":1, "message":n}
                                                     for n,p in details["pages"].items()]})

    def import_image(self, source=None):
        if not self.game or self.busy: return
        src = source or ImageSource(self.window, "导入 PNG").result
        if not src: return
        src = Path(src).resolve()
        if not src.is_file() or src.suffix.lower()!=".png":
            self.status.set(f"无法打开 PNG 文件 {src}")
            return
        dirs = {self.ui / d for a in self.rows.get("atlas", []) for d in a["dirs"]}
        dest = next(iter(dirs)) if len(dirs)==1 else filedialog.askdirectory(initialdir=self.ui, title="选择工作区内的图片目录")
        if not dest: return
        directory = Path(dest).resolve()
        if not directory.is_relative_to(self.ui.resolve()):
            self.status.set("请选择 UI 源目录里的图集目录"); return
        target = directory / Path(src).name
        if Path(src).resolve() != target and (not target.exists() or messagebox.askyesno("更新图片", f"替换 {target.name}？")):
            shutil.copy2(src, target)
        self.refresh()

    def preview(self):
        if self.game:
            result = self.run("preview", "--serve")
            if result: webbrowser.open(result["url"])

    def build(self):
        if not self.game or self.busy: return
        self.busy = True
        self.status.set("正在构建…")
        def work():
            try: item = cli_call(self.cli, self.game, "build")
            except OSError as err: item = (2, {"error": str(err)})
            self.results.put(item)
        threading.Thread(target=work, daemon=True).start()

    def poll(self):
        try: code, result = self.results.get_nowait()
        except queue.Empty: pass
        else:
            self.busy = False
            self.report("build", code, result)
        self.window.after(80, self.poll)

    def report(self, action, code, result):
        diagnostics = list(result.get("diagnostics", []))
        msg = result.get("error") or (f"{action} 完成" if not code else f"{action} 失败")
        if not diagnostics: diagnostics.append({"message":msg})
        self.table("log", diagnostics, ["file", "line", "column", "message"])
        self.status.set(msg)
        self.tabs.select(self.folders["log"])
        if self.log_file:
            with self.log_file.open("a", encoding="utf-8") as f:
                f.write(json.dumps(dict(command=action, exit=code, result=result), ensure_ascii=False)+"\n")

    def locate(self, _):
        record = self.selected("log")
        if record and self.ui and record.get("file"):
            path = (self.ui / record["file"]).resolve()
            if not path.is_file(): return
            line, column = record.get("line", 1), record.get("column", 1)
            viewer = tk.Toplevel(self.window)
            viewer.title(f"{path} · {line}, {column}")
            text = tk.Text(viewer, wrap="none")
            text.pack(fill="both", expand=True)
            text.insert("1.0", path.read_text(encoding="utf-8", errors="replace"))
            start = f"{max(1,line)}.{max(0,column-1)}"
            text.tag_add("location", start, f"{line}.end")
            text.tag_config("location", background="#ffdfa3", foreground="#332810")
            text.see(start)
            text.configure(state="disabled")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--workspace", type=Path)
    parser.add_argument("--import-image", type=Path, help="Import a PNG into the opened workspace")
    parser.add_argument("--cli", type=Path)
    parser.add_argument("--log-file", type=Path)
    args = parser.parse_args()
    window = tk.Tk()
    cli = args.cli or Path(sys.executable).with_name("yio.exe" if os.name == "nt" else "yio")
    try:
        _, actual = cli_call(cli, None, "version")
        if actual.get("cli") != packaged_version():
            raise ValueError(f"需要 Yio {packaged_version()}，当前为 {actual.get('cli')}")
    except (ValueError, OSError) as err:
        messagebox.showerror("Yio 组件", f"{err}\n请从同一发行包安装 yio 与 yio-packer。")
        return 2
    state = Path(os.getenv("YIO_PACKER_STATE") or Path.home() / ".yio" / "packer-recent.json")
    app = Packer(window, cli, state, args.log_file)
    if args.workspace or app.recent: app.open(args.workspace or app.recent[0])
    if args.import_image: window.after_idle(lambda: app.import_image(args.import_image))
    window.mainloop()
    return 0


if __name__ == "__main__":
    sys.exit(main())
