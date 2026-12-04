# Linux Mint 22.x (64-bit, X11)

The Linux edition starts as an always-on-top pill. Use **Expand** to open the
buffer and response panel, then **Collapse** to return to the pill. Drag the
**Drop text** handle to move the dock, or drag the grip in the lower-right
corner to resize the expanded panel.

With the X11 compositor running, the pill and panel use the Windows dock's
3.5% backdrop opacity and dim controls. The dock uses a solid background
without a compositor.

Install the runtime dependencies on Mint 22.x:

```sh
sudo apt update
sudo apt install libgtk-3-0t64 gnome-screenshot
```

Run the release binary with `./b2stealth`. Click the camera button and drag a
rectangle to add a screenshot. Type text in the expanded panel and press Enter,
or drop text onto the dock. **Send** transmits the current buffer to the endpoint
configured in `src/api.rs`.

To build in the included Ubuntu 24.04 environment from the repository root:

```sh
docker build -t b2stealth-linux-build -f packaging/linux/Dockerfile .
docker run --rm -v "$PWD:/src" b2stealth-linux-build cargo build --release --locked
```

The resulting executable is `target/release/b2stealth`. This build requires an
x86-64 Linux Docker engine and network access for the image and Rust crates.
