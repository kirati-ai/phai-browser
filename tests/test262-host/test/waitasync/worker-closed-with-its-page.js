/*---
description: a worker waits with a long timeout; its page is removed (the worker closed with it) and the next test still runs
flags: [async, noStrict]
---*/
var src = 'var s=new Int32Array(new SharedArrayBuffer(4)); Atomics.waitAsync(s,0,0,60000); postMessage(1);';
var w = new Worker(URL.createObjectURL(new Blob([src], {type:'text/javascript'})));
w.onmessage = function () { setTimeout(function () { $DONE(); }, 200); };
