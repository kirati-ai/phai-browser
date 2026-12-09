/*---
description: 5000 waits with the same timeout end in the order they began; a short one begun after a long one ends first
flags: [async]
---*/
var s = new Int32Array(new SharedArrayBuffer(4)), got = [], ps = [];
var long = Atomics.waitAsync(s, 0, 0, 2000).value.then(function () { got.push('long'); });
for (var i = 0; i < 5000; i++) {
  (function (n) {
    ps.push(Atomics.waitAsync(s, 0, 0, 20).value.then(function (v) { assert.sameValue(v, 'timed-out'); got.push(n); }));
  })(i);
}
Promise.all(ps.concat([long])).then(function () {
  assert.sameValue(got.length, 5001);
  for (var i = 0; i < 5000; i++) if (got[i] !== i) throw new Test262Error('out of order at ' + i + ': ' + got[i]);
  assert.sameValue(got[5000], 'long');
}).then($DONE, $DONE);
