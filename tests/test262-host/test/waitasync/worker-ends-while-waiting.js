/*---
description: a worker ends while its waitAsync waits with a timeout; the page goes on
flags: [async]
---*/
var src = 'var s=new Int32Array(new SharedArrayBuffer(4));' +
  'for (var i=0;i<1000;i++) Atomics.waitAsync(s,0,0,60000);' +
  'postMessage(1);';
var w = new Worker(URL.createObjectURL(new Blob([src], {type:'text/javascript'})));
w.onmessage = function () {
  w.terminate();
  setTimeout(function () {
    var s = new Int32Array(new SharedArrayBuffer(4));
    Atomics.waitAsync(s, 0, 0, 10).value.then(function (v) {
      assert.sameValue(v, 'timed-out');
    }).then($DONE, $DONE);
  }, 200);
};
