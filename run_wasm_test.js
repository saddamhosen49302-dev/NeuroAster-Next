const fs = require("fs");
async function runWat() {
  if (typeof WebAssembly.compileStreaming === "function") {
    // সরাসরি .wasm থাকলে:
    if (fs.existsSync("fib_demo.wasm")) {
      const bytes = fs.readFileSync("fib_demo.wasm");
      const imports = {
        env: {
          print_int: (x) => console.log("OUT:", x.toString()),
          print_str: () => {},
          strlen: () => 0n,
        },
      };
      const { instance } = await WebAssembly.instantiate(bytes, imports);
      instance.exports.main();
    } else {
      console.log("আগে fib_demo.wasm তৈরি করুন (wat2wasm fib_demo.wat -o fib_demo.wasm)");
    }
  }
}
runWat();
