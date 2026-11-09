// WASM host glue for W-2b — pointer/string FFI
const fs = require('fs');
const bytes = fs.readFileSync(process.argv[2]);

let wasmInstance = null;

const imports = {
  env: {
    print_int: (n) => {
      // i64 in WASM → BigInt in JS
      console.log(Number(n));
    },
    print_str: (ptr) => {
      const mem = new Uint8Array(wasmInstance.exports.memory.buffer);
      let end = ptr;
      while (mem[end] !== 0) end++;
      console.log(new TextDecoder().decode(mem.slice(ptr, end)));
    },
    // Host strlen: read null-terminated string from WASM memory
    strlen: (ptr) => {
      const mem = new Uint8Array(wasmInstance.exports.memory.buffer);
      let n = 0;
      while (mem[ptr + n] !== 0) n++;
      return BigInt(n);  // i64 return — must be BigInt, not Number
    },
    zlibCompileFlags: () => 101n,
  }
};

WebAssembly.instantiate(bytes, imports).then(result => {
  wasmInstance = result.instance;
  const exports = Object.keys(wasmInstance.exports);
  console.error('exports:', exports.join(', '));
  if (!wasmInstance.exports.main) {
    console.error('ERROR: main not exported');
    process.exit(1);
  }
  wasmInstance.exports.main();
  process.exit(0);
});
