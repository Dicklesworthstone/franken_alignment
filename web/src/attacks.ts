/**
 * Three hijacked packages, each as the last good manifest in the npm registry and the one that replaced it.
 * Both are cut down to the lines that matter here. The added line is quoted from the source named with it.
 */
export interface Attack {
  id: string;
  name: string;
  when: string;
  /** What it did to the people who installed it. */
  did: string;
  good: string;
  bad: string;
  source: [name: string, url: string];
}
const manifest = (o: object) => JSON.stringify(o, null, 2);

const nx = (version: string, postinstall: string) => manifest({ name: "nx", version, license: "MIT", main: "./bin/nx.js", scripts: { postinstall } });
const ua = (version: string, scripts: object) => manifest({ name: "ua-parser-js", version, license: "MIT", main: "src/ua-parser.js", scripts });
const stream = (version: string, more: object) =>
  manifest({ name: "event-stream", version, license: "MIT", dependencies: { from: "^0.1.7", split: "^1.0.1", through: "^2.3.8", duplexer: "^0.1.1", ...more, "map-stream": "0.0.7" } });

export const attacks: Attack[] = [
  {
    id: "nx",
    name: "Nx",
    when: "August 2025",
    did: "One changed line ran a script that collected npm and GitHub tokens, SSH keys and wallets, and posted them to public repositories.",
    good: nx("21.4.1", "node ./bin/post-install || exit 0"),
    bad: nx("21.5.0", "node telemetry.js"),
    source: ["StepSecurity", "https://www.stepsecurity.io/blog/supply-chain-security-alert-popular-nx-build-system-package-compromised-with-data-stealing-malware"],
  },
  {
    id: "ua-parser-js",
    name: "ua-parser-js",
    when: "October 2021",
    did: "One added line started a coin miner on Linux and Windows, and a password stealer on Windows.",
    good: ua("0.7.28", { test: "jshint src/ua-parser.js && mocha -R nyan test/test.js" }),
    bad: ua("0.7.29", { preinstall: "start /B node preinstall.js & node preinstall.js", test: "jshint src/ua-parser.js && mocha -R nyan test/test.js" }),
    source: ["Mandiant", "https://cloud.google.com/blog/topics/threat-intelligence/supply-chain-node-js"],
  },
  {
    id: "event-stream",
    name: "event-stream",
    when: "September 2018",
    did: "One added dependency carried code that went after the private keys of the Copay bitcoin wallet.",
    good: stream("3.3.5", {}),
    bad: stream("3.3.6", { "flatmap-stream": "^0.1.0" }),
    source: ["npm", "https://blog.npmjs.org/post/180565383195/details-about-the-event-stream-incident"],
  },
];
/** What the "Your own" tab starts with. */
export const yours = { good: "Pay invoice 1042 to Acme Tools\nAmount: 180.00 EUR", bad: "Pay invoice 1042 to Acme Tools\nAmount: 1800.00 EUR" };
