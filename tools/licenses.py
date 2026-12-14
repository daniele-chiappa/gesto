"""The Rust crates in gesto's binaries, for the about page and the image.

  licenses.py list OUT   reads OUT/meta-<target>.json (cargo metadata
                         --filter-platform <target>) and writes OUT/crates.json
                         and OUT/dirs.txt: the crates the wasm (gesto-web)
                         and the command (gesto-cli) are built from, normal
                         dependencies only, no proc-macro, no workspace member.
  licenses.py page OUT HTML
                         writes the about page from OUT/crates.json and the
                         license texts copied under OUT/crates/<name>-<version>/.

Run it with python3 -I: the metadata and the texts come from crates.io.
"""
import html
import json
import os
import sys

ROOTS = {"wasm32-unknown-unknown": "gesto-web", "x86_64-unknown-linux-musl": "gesto-cli"}
WHERE = {"gesto-web": "web", "gesto-cli": "cli"}


def reachable(meta, root_name):
    pkgs = {p["id"]: p for p in meta["packages"]}
    members = set(meta["workspace_members"])
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = next(i for i in members if pkgs[i]["name"] == root_name)
    seen, todo = set(), [root]
    while todo:
        cur = todo.pop()
        if cur in seen:
            continue
        seen.add(cur)
        for d in nodes[cur]["deps"]:
            if any(k["kind"] is None for k in d["dep_kinds"]):
                todo.append(d["pkg"])
    out = []
    for i in seen:
        p = pkgs[i]
        if i in members or any("proc-macro" in t["kind"] for t in p["targets"]):
            continue
        out.append(p)
    return out


def cmd_list(out):
    crates = {}
    for target, root in ROOTS.items():
        with open(os.path.join(out, f"meta-{target}.json"), encoding="utf-8") as f:
            meta = json.load(f)
        for p in reachable(meta, root):
            key = f"{p['name']}-{p['version']}"
            c = crates.setdefault(key, {
                "name": p["name"], "version": p["version"],
                "license": p.get("license") or p.get("license_file") or "?",
                "repository": p.get("repository") or "",
                "dir": os.path.dirname(p["manifest_path"]), "in": [],
            })
            c["in"].append(WHERE[root])
    rows = sorted(crates.values(), key=lambda c: (c["name"], c["version"]))
    with open(os.path.join(out, "crates.json"), "w", encoding="utf-8") as f:
        json.dump(rows, f, indent=1)
    with open(os.path.join(out, "dirs.txt"), "w", encoding="utf-8") as f:
        for c in rows:
            f.write(f"{c['name']}-{c['version']}\t{c['dir']}\n")
    print(f"{len(rows)} crates", file=sys.stderr)


PAGE = """<!doctype html>
<html lang="it">
<head>
<meta charset="utf-8">
<meta name="color-scheme" content="light dark">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Riferimenti</title>
<link rel="stylesheet" href="./about.css">
</head>
<body>
<h1>Riferimenti</h1>
<p>Gesto mostra in 3D gli esercizi scritti nelle note: un corpo che li esegue
e i muscoli al lavoro. Gesto è sotto licenza MIT.</p>

<h2>I corpi</h2>
<p>Esportati da <a href="https://github.com/naver/anny" target="_blank" rel="noopener">Anny</a>
(NAVER), topologia MakeHuman: dati di <a href="https://static.makehumancommunity.org/" target="_blank" rel="noopener">MakeHuman</a>
adattati da <a href="https://github.com/makehumancommunity/mpfb2/" target="_blank" rel="noopener">MPFB2</a>,
sotto <a href="https://creativecommons.org/publicdomain/zero/1.0/" target="_blank" rel="noopener">CC0 1.0</a>,
e così questi file. Il codice di Anny (Apache 2.0) li ha generati e non ne fa parte.
<a href="../assets/anny/LICENSE.md">Licenza</a>.</p>

<h2>La mappa dei muscoli</h2>
<p>Mappa dei muscoli derivata da <b>BodyParts3D</b>, © The Database Center for Life Science,
sotto <a href="https://creativecommons.org/licenses/by/4.0/" target="_blank" rel="noopener">CC Attribution 4.0 International</a>
(BodyParts3D 4.0). Modifiche: i muscoli sono portati sul corpo di Anny/MakeHuman e proiettati
sulla sua mappa UV come regioni; i muscoli sono raggruppati e rinominati. Le regioni del gran dorsale
e del retto dell'addome, che BodyParts3D non ha, sono disegnate con regole di Gesto (CC0 1.0);
la mappa intera è distribuita sotto CC BY 4.0 con questa attribuzione.
<a href="../assets/muscles/ATTRIBUTION.md">Attribuzione</a>.</p>

<h2>Il corpo dalle foto</h2>
<p>Per trovare la persona nelle foto la pagina usa
<a href="https://github.com/google-ai-edge/mediapipe" target="_blank" rel="noopener">MediaPipe</a> Tasks Vision
(Google, <code>@mediapipe/tasks-vision</code> 1.2.3) con il modello <i>Pose Landmarker</i> (BlazePose GHUM, heavy),
entrambi sotto <a href="../licenses/vendor/mediapipe/LICENSE-APACHE-standard">Apache License 2.0</a>; nessuna modifica.
Girano nel browser: le foto non lasciano la pagina.
V. Bazarevsky et al., <i>BlazePose: On-device Real-time Body Pose tracking</i>, CVPR Workshop 2020,
<a href="https://arxiv.org/abs/2006.10204" target="_blank" rel="noopener">arXiv:2006.10204</a>.</p>

<h2>Come si stima lo sforzo dei muscoli</h2>
<p>In ogni istante Gesto calcola i carichi delle articolazioni: il peso dei segmenti del corpo
contro le spinte degli appoggi. La parte che ogni azione chiede della sua forza massima è lo
sforzo dei muscoli che la compiono. È una stima statica e lenta: non tiene conto della velocità,
dei muscoli che solo stabilizzano, né di come la forza cambia con l'angolo.</p>
<ul>
<li>Masse e baricentri dei segmenti: P. de Leva, <i>Adjustments to Zatsiorsky-Seluyanov's segment
inertia parameters</i>, Journal of Biomechanics 29 (1996) 1223–1230,
<a href="https://doi.org/10.1016/0021-9290(95)00178-6" target="_blank" rel="noopener">doi:10.1016/0021-9290(95)00178-6</a>.</li>
<li>Forze massime delle articolazioni (Nm per kg, misure isometriche dove ci sono):
anca e ginocchio con la loro variazione con l'angolo, D. E. Anderson, M. L. Madigan, M. A. Nussbaum,
J Biomech 40 (2007) 3105–3113, <a href="https://doi.org/10.1016/j.jbiomech.2007.03.022" target="_blank" rel="noopener">doi:10.1016/j.jbiomech.2007.03.022</a>;
spalla in abduzione, gomito in flessione, polso, caviglia in flessione dorsale, T. Harbo, J. Brincks, H. Andersen,
Eur J Appl Physiol 112 (2012) 267–275, <a href="https://doi.org/10.1007/s00421-011-1975-3" target="_blank" rel="noopener">doi:10.1007/s00421-011-1975-3</a>;
tronco, T. McNeill et al., Spine 5 (1980) 529–538, <a href="https://doi.org/10.1097/00007632-198011000-00008" target="_blank" rel="noopener">doi:10.1097/00007632-198011000-00008</a>;
abduzione e adduzione dell'anca, B. A. M. Goncalves et al., PeerJ 9 (2021) e11521, <a href="https://doi.org/10.7717/peerj.11521" target="_blank" rel="noopener">doi:10.7717/peerj.11521</a>;
flessione plantare, A. Moraux et al., BMC Musculoskelet Disord 14 (2013) 104, <a href="https://doi.org/10.1186/1471-2474-14-104" target="_blank" rel="noopener">doi:10.1186/1471-2474-14-104</a>;
estensione del gomito e adduzione della spalla, K. R. S. Holzbaur et al., J Biomech 40 (2007) 2442–2449, <a href="https://doi.org/10.1016/j.jbiomech.2006.11.013" target="_blank" rel="noopener">doi:10.1016/j.jbiomech.2006.11.013</a>;
spalla in flessione, estensione e rotazione, F. Mayer et al., Int J Sports Med 15 (1994) S19–S25, <a href="https://doi.org/10.1055/s-2007-1021105" target="_blank" rel="noopener">doi:10.1055/s-2007-1021105</a>,
nella raccolta di T. D. Kritzer et al., PeerJ 12 (2024) e16968, <a href="https://doi.org/10.7717/peerj.16968" target="_blank" rel="noopener">doi:10.7717/peerj.16968</a>;
collo, R. Lo Martire et al., Sports Med Open 3 (2017) 16, <a href="https://doi.org/10.1186/s40798-017-0083-2" target="_blank" rel="noopener">doi:10.1186/s40798-017-0083-2</a>.
Le azioni che nessuna di queste misura hanno valori provvisori, segnati come tali nel catalogo.</li>
<li>La scala dei colori è controllata con la simulazione della visione dei colori di
G. M. Machado, M. M. Oliveira, L. A. F. Fernandes, <i>A physiologically-based model for simulation
of color vision deficiency</i>, IEEE TVCG 15 (2009) 1291–1298,
<a href="https://doi.org/10.1109/TVCG.2009.113" target="_blank" rel="noopener">doi:10.1109/TVCG.2009.113</a>:
i livelli restano distinti anche con protanopia, deuteranopia e tritanopia.</li>
<li>I nomi dei muscoli per i collegamenti: gli identificativi di <a href="https://wger.de/" target="_blank" rel="noopener">wger</a>
e i nomi di <a href="https://github.com/yuhonas/free-exercise-db" target="_blank" rel="noopener">free-exercise-db</a> (Unlicense).</li>
</ul>

<h2>I componenti Rust ({count})</h2>
<p>Il motore della pagina (WebAssembly) e il comando <code>gesto</code> sono compilati da
questi crate, ciascuno con la sua licenza; i testi sono quelli dei loro pacchetti
(<code>-standard</code>: il pacchetto non ne ha, è il testo della licenza).</p>
<table>
<tr><th>Crate</th><th>Versione</th><th>Licenza</th><th>Dove</th><th>Testi</th></tr>
{rows}
</table>
</body>
</html>
"""


def standard_apache(out):
    """The text of the Apache License 2.0 as another crate's package holds
    it, for a crate whose package has none."""
    root = os.path.join(out, "crates")
    for key in sorted(os.listdir(root)):
        for name in sorted(os.listdir(os.path.join(root, key))):
            if name.upper() in ("LICENSE-APACHE", "LICENSE-APACHE.TXT", "LICENSE-APACHE.MD"):
                with open(os.path.join(root, key, name), encoding="utf-8") as f:
                    text = f.read()
                if text.lstrip().startswith("Apache License") and "Version 2.0, January 2004" in text:
                    return text
    return None


def cmd_page(out, dest):
    with open(os.path.join(out, "crates.json"), encoding="utf-8") as f:
        rows = json.load(f)
    apache = standard_apache(out)
    lines, missing = [], []
    for c in rows:
        key = f"{c['name']}-{c['version']}"
        d = os.path.join(out, "crates", key)
        files = sorted(os.listdir(d)) if os.path.isdir(d) else []
        if not files and apache and "Apache-2.0" in c["license"]:
            # The package carries no text: the license's standard one.
            os.makedirs(d, exist_ok=True)
            with open(os.path.join(d, "LICENSE-APACHE-standard"), "w", encoding="utf-8") as f:
                f.write(apache)
            files = ["LICENSE-APACHE-standard"]
            print(f"{key}: the standard text of Apache-2.0", file=sys.stderr)
        if not files:
            missing.append(key)
        texts = " ".join(
            f'<a href="../licenses/crates/{html.escape(key)}/{html.escape(n)}">{html.escape(n)}</a>' for n in files
        ) or "nel pacchetto nessun testo"
        name = html.escape(c["name"])
        if c["repository"].startswith("https://"):
            name = f'<a href="{html.escape(c["repository"])}" target="_blank" rel="noopener">{name}</a>'
        where = ", ".join("pagina" if w == "web" else "comando" for w in sorted(c["in"], reverse=True))
        lines.append(
            f"<tr><td>{name}</td><td>{html.escape(c['version'])}</td><td>{html.escape(c['license'])}</td>"
            f"<td>{where}</td><td>{texts}</td></tr>"
        )
    with open(dest, "w", encoding="utf-8") as f:
        f.write(PAGE.replace("{count}", str(len(rows))).replace("{rows}", "\n".join(lines)))
    # MediaPipe and its model (tools/vendor-fetch.sh): the package has no
    # text, the license's standard one.
    if not apache:
        sys.exit("no standard Apache-2.0 text for MediaPipe")
    d = os.path.join(out, "vendor", "mediapipe")
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "LICENSE-APACHE-standard"), "w", encoding="utf-8") as f:
        f.write(apache)
    if missing:
        print(f"no license text in the package of {len(missing)}: {', '.join(missing)}", file=sys.stderr)


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "list":
        cmd_list(sys.argv[2])
    elif len(sys.argv) == 4 and sys.argv[1] == "page":
        cmd_page(sys.argv[2], sys.argv[3])
    else:
        sys.exit(__doc__)
