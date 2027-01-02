// Tom QA: the JS engine tests, the Rust core against the JS reference, TomKit (Swift) tests, and a Hank browser smoke of the web app.
// Plain compile-and-unit suites only; nothing here opens a UI, simulator or audio. Screenshots of the native app go through Hank in the guest
// (apple/scripts/build-guest-app.sh + apple/qa/screens.shots.json), never on the host.
import { homedir } from 'node:os';
import { join } from 'node:path';
const CARGO = ['--manifest-path', 'core/Cargo.toml', '--offline', '--release'];
export default {
  name: 'Tom',
  // GitHub's Macs run the same suites (.github/pipeline.json); `soren pull` brings the results to the QA page.
  github: { repo: 'blaineam/Tom', workflow: 'pipeline.yml' },
  suites: {
    unit: { type: 'cmd', cmd: 'npm', args: ['test'], description: 'engine tests (node --test)', tags: ['regression'] },
    core: { type: 'cmd', cmd: 'cargo', args: ['test', ...CARGO], env: { PATH: `${homedir()}/.cargo/bin:${process.env.PATH}` }, description: 'Rust core vs the JS reference vectors, C interface, exports', tags: ['regression'] },
    tomkit: { type: 'cmd', cmd: 'swift', args: ['test', '--package-path', 'apple/TomKit', '--build-path', join(homedir(), 'Library/Caches/soren/tomkit-build')], env: { PATH: `${homedir()}/.cargo/bin:${process.env.PATH}` }, description: 'TomKit: engine, composer, exports, stems, mixer (needs apple/TomCore.xcframework: apple/scripts/build-xcframework.sh)', tags: ['regression'] },
    syntax: { type: 'node-check', files: ['web/app.js', 'web/fx-worker.js', 'tom.mjs', 'scripts/'], description: 'node --check over the app and scripts' },
    'apple-build-macos': { type: 'xcodebuild-test', action: 'build', platform: 'macos', project: 'apple/Tom.xcodeproj', scheme: 'Tom', xcodegen: true, destination: 'platform=macOS', description: 'the Mac app compiles (needs apple/scripts/build-xcframework.sh first)', tags: ['apple'] },
    'apple-build-ios': { type: 'xcodebuild-test', action: 'build', platform: 'ios', project: 'apple/Tom.xcodeproj', scheme: 'Tom', xcodegen: true, destination: 'platform=iOS Simulator,name=iPhone 17 Pro', description: 'the iPhone app compiles (needs apple/scripts/build-xcframework.sh first)', tags: ['apple'] },
    'hank-web': {
      tags: ['regression'], type: 'hank', flow: 'qa/app.flow.json', out: 'soren-artifacts/hank-web', lease: 'web',
      description: 'the web app opened in Chrome through Hank: it loads, shows its title, screenshot kept',
      serve: { cmd: 'node', args: ['scripts/serve-site.mjs', '{port}'], url: 'http://127.0.0.1:{port}' },
    },
  },
  release: { requireGreen: ['unit', 'core', 'tomkit', 'hank-web'] },
};
