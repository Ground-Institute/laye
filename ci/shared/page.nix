# 「[Fable 5.2] What laye's page is built with, in the workflow that photographs it and the one that」
# 「[Fable 5.2] puts it in the app.」
rec {
  wasmBindgen = "0.2.121";
  bindgen = arch: {
    name = "wasm-bindgen ${wasmBindgen}";
    run = ''
      curl -sSL "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/${wasmBindgen}/wasm-bindgen-${wasmBindgen}-${arch}.tar.gz" | tar -xz
      echo "$PWD/wasm-bindgen-${wasmBindgen}-${arch}" >> "$GITHUB_PATH"
    '';
  };
  # 「[Opus 5.5] The bun app/page.sh builds the page's TypeScript with.」
  bunVersion = "1.3.9";
  bun = arch: {
    name = "bun ${bunVersion}";
    run = ''
      curl -sSL -o bun.zip "https://github.com/oven-sh/bun/releases/download/bun-v${bunVersion}/bun-${arch}.zip"
      unzip -q bun.zip
      echo "$PWD/bun-${arch}" >> "$GITHUB_PATH"
    '';
  };
}
