const fs = require('fs');
const wasmPath = process.argv[2];

const importObject = {
  env: {
    print_str: () => {},
    print_int: () => {}
  }
};

(async () => {
  const buf = fs.readFileSync(wasmPath);
  const mod = await WebAssembly.instantiate(buf, importObject);
  const exports = mod.instance.exports;
  console.log('Exports:', Object.keys(exports));
  
  if (typeof exports.main !== 'function') {
    console.error('ERROR: no main export');
    process.exit(2);
  }
  
  const result = exports.main();
  const numResult = typeof result === 'bigint' ? Number(result) : result;
  console.log('main() returned:', numResult, `(raw: ${result}, type: ${typeof result})`);
  console.log('Expected 6 (XOR bits 0b0110):', numResult === 6 ? 'PASS' : 'FAIL');
  process.exit(numResult === 6 ? 0 : 1);
})();