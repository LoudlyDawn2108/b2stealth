# Linux Mint 22.x (64-bit, X11)

The Linux edition looks and behaves like the Windows dock. It starts as an
always-on-top pill with no taskbar entry, and clicking it does not take the
keyboard focus from the app underneath. From left to right, the pill holds:

- the capture button
- the dashed drop zone
- the number of text and image entries in the buffer
- **×** to clear the buffer
- the power button to quit
- **▶** to open the panel
- the square visibility toggle at the right edge

Drag any empty part of the dock to move it.

The panel opens on the tab you last used. It has **Buffer** and **Response**
tabs, **◀** to fold it back into the pill, and the same visibility toggle.
Drag its edges to resize it; it reopens at that size. The mouse wheel scrolls
the list or the reply. The visibility toggle hides everything except itself,
plus the capture button and drop zone on the pill, and clicks pass through
the hidden parts.

The unlabelled box at the bottom of the Buffer tab is the Send button. Clicking
it hides the panel while the request runs. When the reply
arrives, the dock returns as the pill. Press **▶** to read the reply on the
Response tab. The buffer is kept until you clear it.

With the X11 compositor running, the dock uses the Windows dock's 3.5%
backdrop opacity and dim controls. Without a compositor, it uses a solid
background and stronger colours.

Install the runtime dependencies on Mint 22.x:

```sh
sudo apt update
sudo apt install libgtk-3-0t64
```

Run the release binary with `./b2stealth`. Click the camera button and drag a
rectangle to add a screenshot. The screen freezes unchanged while you drag; only
a faint outline of the rectangle is drawn. Press Esc or right-click to cancel.
Drop text onto the dock to add it to the buffer. The Send button posts the
current buffer to an
OpenAI-compatible `/chat/completions` endpoint. The endpoint, model and key come
from `.env` in the repository root and are embedded at build time (see
`.env.example`). The `B2STEALTH_API_BASE_URL`, `B2STEALTH_MODEL` and
`B2STEALTH_API_KEY` environment variables override them at run time.

## Test with a local server

From the extracted release folder, run `python3 local_api.py` in one Mint
terminal. This echoes text and reports how many screenshots arrived without
contacting an external service. For real replies, run
`python3 local_api.py --openrouter` instead. Enter your key at the hidden
prompt or set `OPENROUTER_API_KEY` in the server's environment. In this mode,
the server sends prompts and screenshots to OpenRouter.

OpenRouter mode defaults to `openrouter/free`. To select a model, use
`--model MODEL_ID` or set `OPENROUTER_MODEL`. Choose a model with image input
support when testing screenshots.

In another terminal on the Mint desktop, from the same folder, run:

```sh
B2STEALTH_API_BASE_URL=http://127.0.0.1:8765 ./b2stealth
```

From the repository, the server script is at `tools/local_api.py`. It uses only
Python's standard library. Use `--port` if 8765 is in use and set the app's URL
to the same port.

To build in the included Ubuntu 24.04 environment from the repository root:

```sh
docker build -t b2stealth-linux-build -f packaging/linux/Dockerfile .
docker run --rm -v "$PWD:/src" b2stealth-linux-build cargo build --release --locked
```

The resulting executable is `target/release/b2stealth`. This build requires an
x86-64 Linux Docker engine and network access for the image and Rust crates.
