"""
Extracts all embedded protobufjs JSON descriptors (ls_base, ls_config, ls_game,
ls_monitor, ls_window, ls_audio, ls_canvas, ls_layout, ls_rtmp,
ls_videoqualitymanager, ls_proxycall, ls_state, ttlh_proto, etc.) from an
installed TikTok LIVE Studio 1.41.2 main-bundle.js into bridge/proto/mediasdk_proto.json.

Read-only against C:\\Program Files\\TikTok LIVE Studio\\1.41.2.
"""

import json
import os
import pathlib
import re
import subprocess
import sys


def _parse_semver(raw: str):
    m = re.match(r"^v?(\d+)\.(\d+)\.(\d+)", (raw or "").strip(), re.I)
    return (int(m.group(1)), int(m.group(2)), int(m.group(3))) if m else None


def resolve_default_main_bundle() -> pathlib.Path:
    rel = pathlib.Path("resources") / "app" / "electron" / "main-bundle.js"
    roots = []
    if os.environ.get("TTL_SOURCE_DIR", "").strip():
        roots.append(pathlib.Path(os.environ["TTL_SOURCE_DIR"].strip()))
    roots.extend([
        pathlib.Path(r"C:\Program Files\TikTok LIVE Studio"),
        pathlib.Path(r"C:\Program Files (x86)\TikTok LIVE Studio"),
    ])
    if os.environ.get("LOCALAPPDATA"):
        lad = pathlib.Path(os.environ["LOCALAPPDATA"])
        roots.extend([lad / "Programs" / "TikTok LIVE Studio", lad / "TikTok LIVE Studio"])

    for base in roots:
        if (base / rel).is_file():
            return base / rel
        if not base.is_dir():
            continue
        cfg_path = base / "launcher_config.json"
        if cfg_path.is_file():
            try:
                cfg = json.loads(cfg_path.read_text(encoding="utf-8-sig"))
                cur = str(cfg.get("cur_path", "")).strip()
                if cur and (base / cur / rel).is_file():
                    return base / cur / rel
            except Exception:
                pass
        best = None
        for sub in base.iterdir():
            if not sub.is_dir() or not (sub / rel).is_file():
                continue
            ver = None
            pkg = sub / "resources" / "app" / "package.json"
            if pkg.is_file():
                try:
                    ver = _parse_semver(json.loads(pkg.read_text(encoding="utf-8-sig")).get("version", ""))
                except Exception:
                    pass
            ver = ver or _parse_semver(sub.name) or (0, 0, 0)
            if best is None or ver > best[0]:
                best = (ver, sub / rel)
        if best is not None:
            return best[1]

    return pathlib.Path(r"C:\Program Files\TikTok LIVE Studio\1.41.2") / rel


def extract_balanced_object(src: str, open_brace_idx: int) -> str:
    depth = 0
    in_str = None
    escape = False
    for idx in range(open_brace_idx, len(src)):
        ch = src[idx]
        if in_str:
            if escape:
                escape = False
            elif ch == "\\":
                escape = True
            elif ch == in_str:
                in_str = None
            continue
        if ch in ('"', "'", "`"):
            in_str = ch
        elif ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return src[open_brace_idx : idx + 1]
    raise ValueError(f"Unbalanced object starting at {open_brace_idx}")


def main() -> int:
    bundle_path = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else resolve_default_main_bundle()
    out_path = (
        pathlib.Path(sys.argv[2])
        if len(sys.argv) > 2
        else pathlib.Path(__file__).resolve().parent.parent / "bridge" / "proto" / "mediasdk_proto.json"
    )

    text = bundle_path.read_text(encoding="utf-8", errors="ignore")
    # Match `<varName>={ls_...` or `<varName>={ttlh_...` right before `.addJSON(<varName>)`
    add_calls = list(re.finditer(r"\.addJSON\(([A-Za-z0-9_$]+)\)", text))
    js_objects = []

    for m in add_calls:
        var_name = m.group(1)
        window_start = max(0, m.start() - 200_000)
        window = text[window_start : m.start()]
        assign_iter = list(re.finditer(rf"\b{re.escape(var_name)}\s*=\s*\{{", window))
        if not assign_iter:
            continue
        last_assign = assign_iter[-1]
        brace_pos = window_start + last_assign.end() - 1
        obj_literal = extract_balanced_object(text, brace_pos)
        if '"nested"' in obj_literal or "nested:" in obj_literal:
            js_objects.append(obj_literal)

    if not js_objects:
        raise RuntimeError("No protobufjs JSON descriptors found in main-bundle.js")

    # Use Node in a pure VM sandbox (no require, no IO) to evaluate the inert JS object literals into canonical JSON
    eval_script = (
        "const vm = require('node:vm');\n"
        "const literals = " + json.dumps(js_objects) + ";\n"
        "const merged = { nested: {} };\n"
        "for (const lit of literals) {\n"
        "  const obj = vm.runInNewContext('(' + lit + ')', Object.create(null), { timeout: 1000 });\n"
        "  for (const [k, v] of Object.entries(obj)) {\n"
        "    if (!merged.nested[k]) merged.nested[k] = v;\n"
        "    else if (v && v.nested && merged.nested[k].nested) Object.assign(merged.nested[k].nested, v.nested);\n"
        "  }\n"
        "}\n"
        "process.stdout.write(JSON.stringify(merged, null, 2));\n"
    )

    raw_json = subprocess.check_output(
        ["node", "-"], input=eval_script, text=True, encoding="utf-8"
    )
    parsed = json.loads(raw_json)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(raw_json, encoding="utf-8")
    namespaces = sorted(parsed.get("nested", {}).keys())
    print(f"Extracted {len(namespaces)} MediaSDK Protobuf namespaces -> {out_path} ({len(raw_json)} bytes)")
    print("Namespaces:", ", ".join(namespaces))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
