#!/usr/bin/env python3
"""Local test server for the B2Stealth chat API."""

import argparse
from getpass import getpass
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
import sys
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen


OPENROUTER_URL = "https://openrouter.ai/api/v1/chat/completions"
MAX_BODY_BYTES = 32 * 1024 * 1024


def echo(prompt, images):
    parts = [prompt] if prompt else []
    if images:
        parts.append(f"[{len(images)} image(s)]")
    return "\n".join(parts)


def openrouter_reply(prompt, images, *, key, model):
    content = prompt
    if images:
        content = [{"type": "text", "text": prompt or "Describe the attached images."}]
        content.extend(
            {"type": "image_url", "image_url": {"url": image}} for image in images
        )
    request = Request(
        OPENROUTER_URL,
        data=json.dumps({
            "model": model,
            "messages": [{"role": "user", "content": content}],
            "stream": False,
        }).encode("utf-8"),
        headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json"},
    )
    try:
        with urlopen(request, timeout=60) as response:
            result = json.load(response)
    except HTTPError as error:
        error.close()
        hint = {
            400: "Check the model ID and its support for image input.",
            401: "Check your API key.",
            402: "Check your credits or choose a free model.",
            404: "Check whether the model is available for this input.",
            429: "Try again later or choose another model.",
        }.get(error.code, "Try again or check OpenRouter.")
        raise RuntimeError(f"OpenRouter returned HTTP {error.code}. {hint}") from None
    except (URLError, TimeoutError):
        raise RuntimeError("Could not reach OpenRouter or the request timed out.") from None
    except (ValueError, UnicodeError):
        raise RuntimeError("OpenRouter returned an unreadable response.") from None

    try:
        text = result["choices"][0]["message"]["content"]
    except (KeyError, IndexError, TypeError):
        text = None
    if not isinstance(text, str) or not text:
        raise RuntimeError("OpenRouter returned no text. Try a different model.")
    return text


class ChatHandler(BaseHTTPRequestHandler):
    timeout = 15

    def do_POST(self):
        if self.path != "/chat/message":
            self.send_json(404, {"error": "Use POST /chat/message."})
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if length > MAX_BODY_BYTES:
                self.send_json(413, {"error": "Request body exceeds 32 MiB."})
                return
            if length <= 0:
                raise ValueError
            data = json.loads(self.rfile.read(length))
            prompt = data["prompt"]
            images = data.get("images_base64", [])
            if not isinstance(prompt, str) or not isinstance(images, list):
                raise ValueError
            if any(not isinstance(image, str) or not image.startswith("data:image/") for image in images):
                raise ValueError
        except (KeyError, TypeError, ValueError, UnicodeError):
            self.send_json(400, {"error": "Expected a prompt string and optional image data URLs."})
            return

        try:
            text = self.server.reply(prompt, images) if prompt or images else ""
        except RuntimeError as error:
            self.send_json(502, {"error": str(error)})
            return
        self.send_json(200, {"text": text})

    def send_json(self, status, data):
        body = json.dumps(data).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=8765)
    parser.add_argument("--openrouter", action="store_true", help="send requests to OpenRouter")
    parser.add_argument("--model", default=os.getenv("OPENROUTER_MODEL") or "openrouter/free")
    args = parser.parse_args()
    reply = echo
    mode = "offline echo"
    if args.openrouter:
        key = os.getenv("OPENROUTER_API_KEY", "").strip()
        if not key and sys.stdin.isatty():
            key = getpass("OpenRouter API key: ").strip()
        if not key:
            parser.error("set OPENROUTER_API_KEY or enter the key in a terminal")

        def reply(prompt, images):
            return openrouter_reply(prompt, images, key=key, model=args.model)

        mode = f"OpenRouter ({args.model})"

    with ThreadingHTTPServer(("127.0.0.1", args.port), ChatHandler) as server:
        server.reply = reply
        print(f"Listening on http://127.0.0.1:{server.server_port} in {mode} mode.", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass


if __name__ == "__main__":
    main()
