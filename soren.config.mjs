// Tom QA: the engine tests, and a Hank browser smoke of the web app (web/ + lib/ served as Pages does).
export default {
  name: 'Tom',
  suites: {
    unit: { type: 'cmd', cmd: 'npm', args: ['test'], description: 'engine tests (node --test)', tags: ['regression'] },
    syntax: { type: 'node-check', files: ['web/app.js', 'web/fx-worker.js', 'tom.mjs', 'scripts/'], description: 'node --check over the app and scripts' },
    'hank-web': {
      tags: ['regression'], type: 'hank', flow: 'qa/app.flow.json', out: 'soren-artifacts/hank-web', lease: 'web',
      description: 'the web app opened in Chrome through Hank: it loads, shows its title, screenshot kept',
      serve: { cmd: 'node', args: ['scripts/serve-site.mjs', '{port}'], url: 'http://127.0.0.1:{port}' },
    },
  },
  release: { requireGreen: ['unit', 'hank-web'] },
};
