const fs = require('fs');
const bytes = fs.readFileSync(process.argv[2]);

let wasmInstance = null;

const imports = {
  env: {
    print_int: (n) => {
      console.log(Number(n));
    },
    print_str: (ptr) => {
      const mem = new Uint8Array(wasmInstance.exports.memory.buffer);
      let end = ptr;
      while (mem[end] !== 0) end++;
      console.log(new TextDecoder().decode(mem.slice(ptr, end)));
    },
    strlen: (ptr) => {
      const mem = new Uint8Array(wasmInstance.exports.memory.buffer);
      let n = 0;
      while (mem[ptr + n] !== 0) n++;
      return BigInt(n);
    },
    zlibCompileFlags: () => 101n,
    // NEW: real host-side pointer return via bump_malloc
    add: (a, b) => a + b,
    sum_point: (ptr) => { const dv = new DataView(wasmInstance.exports.memory.buffer); return dv.getBigInt64(ptr, true) + dv.getBigInt64(ptr + 8, true); },
    sqlite3_open: (fn_ptr, ppDb) => { const handle = wasmInstance.exports.bump_malloc(16); const dv = new DataView(wasmInstance.exports.memory.buffer); dv.setUint32(ppDb, handle, true); return 0n; },
    sqlite3_close: (db) => 0n,
    sqlite3_open: (fn_ptr, ppDb) => { const handle = wasmInstance.exports.bump_malloc(16); new DataView(wasmInstance.exports.memory.buffer).setUint32(ppDb, handle, true); return 0n; },
    sqlite3_close: (db) => 0n,
    strcmp: (a, b) => { const mem = new Uint8Array(wasmInstance.exports.memory.buffer); const sa = new TextDecoder().decode(mem.slice(a, a+100).filter(x=>x)).split('\\0')[0]; const sb = new TextDecoder().decode(mem.slice(b, b+100).filter(x=>x)).split('\\0')[0]; return BigInt(sa < sb ? -1 : sa > sb ? 1 : 0); },
    sum_point: (ptr) => { const dv = new DataView(wasmInstance.exports.memory.buffer); return dv.getBigInt64(ptr, true) + dv.getBigInt64(ptr + 8, true); },
    sqlite3_open: (fn_ptr, ppDb) => { const handle = wasmInstance.exports.bump_malloc(16); const dv = new DataView(wasmInstance.exports.memory.buffer); dv.setUint32(ppDb, handle, true); return 0n; },
    sqlite3_close: (db) => 0n,
    sqlite3_open: (fn_ptr, ppDb) => { const handle = wasmInstance.exports.bump_malloc(16); new DataView(wasmInstance.exports.memory.buffer).setUint32(ppDb, handle, true); return 0n; },
    sqlite3_close: (db) => 0n,
    zlibVersion: () => {
      const s = '1.2.13\0';
      const encoded = new TextEncoder().encode(s);
      const ptr = wasmInstance.exports.bump_malloc(encoded.length);
      new Uint8Array(wasmInstance.exports.memory.buffer, ptr, encoded.length).set(encoded);
      return ptr;
    },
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






