# Source before cargo on macOS arm64: tch cannot download libtorch there, so reuse the PyTorch 2.15.0 wheel.
#   uv venv ~/.cache/sts2-tas-torch --python 3.13 && VIRTUAL_ENV=~/.cache/sts2-tas-torch uv pip install torch==2.15.0
export TORCH_VENV="${TORCH_VENV:-$HOME/.cache/sts2-tas-torch}"
export PATH="$TORCH_VENV/bin:$PATH"
export LIBTORCH_USE_PYTORCH=1
TORCH_LIB="$("$TORCH_VENV/bin/python" -c 'import os, torch; print(os.path.join(os.path.dirname(torch.__file__), "lib"))' 2>/dev/null)"
export DYLD_LIBRARY_PATH="$TORCH_LIB${DYLD_LIBRARY_PATH:+:$DYLD_LIBRARY_PATH}"
export RUSTFLAGS="-C link-arg=-Wl,-rpath,$TORCH_LIB${RUSTFLAGS:+ $RUSTFLAGS}"
