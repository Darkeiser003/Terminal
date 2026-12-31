// La suite «github»: las mismas pruebas que hace GitHub al subir un commit.
// Los flujos de .github/workflows solo eligen el equipo y llaman aquí, así que
// lo que pasa en el PC es lo que pasa allí. En local se prueba una copia limpia
// de lo que entraría en el commit (lo que Git ignora no está), con las
// variables y el PATH de un equipo recién hecho; lo de Linux, en una Ubuntu de
// WSL aparte.
//
//   npm run ci:github                    todo, antes del commit
//   npm run ci:github -- --prepare       deja lista la Ubuntu (una vez)
//   npm run ci:github -- --job quality   solo un trabajo (o varios, con comas)
//   npm run ci:github -- --no-linux      solo lo que se puede hacer en este equipo
//   npm run ci:github -- --list
//   … --here                             aquí mismo, sin copia: lo que usa GitHub
//   … --checks                           todo check:local, sin parar en el primer fallo
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
    appendFileSync, chmodSync, copyFileSync, createWriteStream, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync,
} from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { delimiter, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { runScripts, splitChain } from './run-checks.mjs';

// Versiones fijas, aquí y en GitHub: con «la última», una regla nueva de
// shellcheck o de clippy tumbaba un commit que no había tocado nada de eso.
export const NODE = '22.12.0';
export const RUST = '1.101.0';
export const DISTRO = { name: 'WTerminal-CI', image: 'Ubuntu-26.04' };
const gh = (repo, tag, file) => `https://github.com/${repo}/releases/download/${tag}/${file}`;
export const TOOLS = {
    shellcheck: {
        linux: [gh('koalaman/shellcheck', 'v0.12.0', 'shellcheck-v0.12.0.linux.x86_64.tar.xz'), '28827970d4166f58329182a0593f506ea54b40e34f18414ff43392baff9dc754'],
        win32: [gh('koalaman/shellcheck', 'v0.12.0', 'shellcheck-v0.12.0.zip'), '42c9b96f4fe8a066c2895af28eb6ddfc95cc90ec17d0b7ddb8ced40237418507'],
    },
    gitleaks: {
        linux: [gh('gitleaks/gitleaks', 'v8.30.1', 'gitleaks_8.30.1_linux_x64.tar.gz'), '551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb'],
        win32: [gh('gitleaks/gitleaks', 'v8.30.1', 'gitleaks_8.30.1_windows_x64.zip'), 'd29144deff3a68aa93ced33dddf84b7fdc26070add4aa0f4513094c8332afc4e'],
    },
    actionlint: {
        linux: [gh('rhysd/actionlint', 'v1.7.12', 'actionlint_1.7.12_linux_amd64.tar.gz'), '8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8'],
        win32: [gh('rhysd/actionlint', 'v1.7.12', 'actionlint_1.7.12_windows_amd64.zip'), '6e7241b51e6817ea6a047693d8e6fed13b31819c9a0dd6c5a726e1592d22f6e9'],
    },
    zizmor: {
        linux: [gh('zizmorcore/zizmor', 'v1.33.1', 'zizmor-x86_64-unknown-linux-gnu.tar.gz'), '3e6a301c7a820a2501915f5a9de8c0486da82bdec7965f068477538a98743d43'],
        win32: [gh('zizmorcore/zizmor', 'v1.33.1', 'zizmor-x86_64-pc-windows-msvc.zip'), 'f02ebeedf651da468b4de19d31f0609050af74e11be41dc46d82e355cf44f68b'],
    },
    'cargo-audit': {
        linux: [gh('rustsec/rustsec', 'cargo-audit/v0.23.0', 'cargo-audit-x86_64-unknown-linux-musl-v0.23.0.tgz'), '4f01c74ed84b2dffd0b1d37012a62cdf2a92c96e25bdf8eec7fcc0d4d3eb7811'],
    },
    'cargo-deny': {
        linux: [gh('EmbarkStudios/cargo-deny', '0.22.3', 'cargo-deny-0.22.3-x86_64-unknown-linux-musl.tar.gz'), 'f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c'],
    },
    // El equipo de GitHub ya lo trae; la Ubuntu de pruebas, no.
    pwsh: {
        linux: [gh('PowerShell/PowerShell', 'v7.7.1', 'powershell-7.7.1-linux-x64.tar.gz'), 'a65a8c81e51dbc4d4f492c737b0a0c635444107748bfb470b04819932dde79eb'],
    },
    // En GitHub lo pone actions/setup-node.
    node: {
        linux: [`https://nodejs.org/dist/v${NODE}/node-v${NODE}-linux-x64.tar.xz`, '22982235e1b71fa8850f82edd09cdae7e3f32df1764a9ec298c72d25ef2c164f'],
        win32: [`https://nodejs.org/dist/v${NODE}/node-v${NODE}-win-x64.zip`, '2b8f2256382f97ad51e29ff71f702961af466c4616393f767455501e6aece9b8'],
    },
};

const APP_LIBRARIES = ['libwebkit2gtk-4.1-dev', 'libappindicator3-dev', 'librsvg2-dev', 'patchelf'];
const CARGO = '--manifest-path src-tauri/Cargo.toml';
const NPM_CI = { name: 'Dependencias npm desde el lockfile', run: 'npm ci', needed: true };
const RUST_CHECKS = [
    { name: 'Clippy sin avisos', run: `cargo clippy ${CARGO} --all-targets --locked -- -D warnings` },
    { name: 'Pruebas de Rust', run: `cargo test ${CARGO} --locked` },
];

// `needed`: si falla, lo demás no puede ejecutarse. Los otros pasos se hacen
// todos aunque falle uno: un solo commit enseña todos los errores.
export const JOBS = {
    quality: {
        name: 'Calidad, tests y dependencias',
        os: ['linux'],
        apt: APP_LIBRARIES,
        rust: ['rustfmt', 'clippy'],
        tools: ['actionlint', 'zizmor', 'cargo-audit', 'cargo-deny'],
        steps: [
            NPM_CI,
            { name: 'Vulnerabilidades altas en npm', run: 'npm audit --audit-level=high --ignore-scripts' },
            { name: 'Comprobaciones locales del repositorio', run: 'node scripts/github-suite.mjs --checks' },
            { name: 'Formato de Rust', run: `cargo fmt ${CARGO} --check` },
            { name: 'Formato del fuzzer', run: 'cargo fmt --manifest-path fuzz/Cargo.toml --check' },
            ...RUST_CHECKS,
            { name: 'Vulnerabilidades en Cargo.lock', run: 'cargo audit --file src-tauri/Cargo.lock' },
            { name: 'Vulnerabilidades en el Cargo.lock del fuzzer', run: 'cargo audit --file fuzz/Cargo.lock' },
            { name: 'Licencias y orígenes de Rust', run: 'cargo deny --manifest-path src-tauri/Cargo.toml check' },
            { name: 'Licencias y orígenes del fuzzer', run: 'cargo deny --manifest-path fuzz/Cargo.toml check' },
        ],
    },
    // El código `#[cfg(windows)]` no se compila en Linux. `build.rs` necesita la
    // pareja ConPTY oficial, que se descarga y verifica.
    'windows-rust': {
        name: 'Rust en Windows (clippy y pruebas)',
        os: ['win32'],
        rust: ['clippy'],
        steps: [{ name: 'ConPTY oficial verificado', run: 'node scripts/prepare-conpty.mjs', needed: true }, ...RUST_CHECKS],
    },
    'toolbar-layout': {
        name: 'Barra adaptable',
        os: ['linux', 'win32'],
        env: { E2E_CAPTURE_DIR: 'test-results/toolbar-layout' },
        steps: [
            NPM_CI,
            {
                name: 'Navegador de pruebas',
                run: `npx playwright install chromium --only-shell${process.platform === 'linux' ? ' --with-deps' : ''}`,
                needed: true,
            },
            { name: 'La barra en todos los anchos', run: 'npm run test:toolbar-layout' },
        ],
    },
    'shell-policy': {
        name: 'Shell y secretos',
        os: ['linux', 'win32'],
        tools: ['shellcheck', 'gitleaks', 'actionlint', 'zizmor'],
        steps: [
            { name: 'shellcheck en todos los scripts', run: () => `shellcheck ${git('ls-files', '*.sh').join(' ')}` },
            { name: 'gitleaks: ninguna clave en el código', run: 'gitleaks git --no-banner --redact --verbose .' },
            { name: 'Flujos de GitHub: sintaxis y seguridad', run: 'npm run check:github-security' },
        ],
    },
    'linux-build': {
        name: 'Build Linux/AppImage',
        os: ['linux'],
        apt: [...APP_LIBRARIES, 'fuse3', 'file'],
        rust: [],
        env: { LTERMINAL_REQUIRE_SIGNING: '0' },
        steps: [NPM_CI, { name: 'Compilar la AppImage', run: 'npm run dist:linux -- --no-run --no-extended-tests --no-install' }],
    },
};

const root = resolve(fileURLToPath(new URL('..', import.meta.url)));
const git = (...args) => {
    const result = spawnSync('git', args, { cwd: root, encoding: 'utf8', windowsHide: true });
    if (result.status !== 0) throw new Error(`git ${args[0]}: ${result.stderr}`);
    return result.stdout.split('\n').filter(Boolean);
};

export function parseGithubArgs(argv, platform = process.platform) {
    const options = { jobs: null, here: false, prepare: false, list: false, checks: false, 'no-linux': false };
    for (let index = 0; index < argv.length; index += 1) {
        if (argv[index] === '--job') options.jobs = (argv[index += 1] ?? '').split(',').filter(Boolean);
        else if (['--here', '--prepare', '--list', '--checks', '--no-linux'].includes(argv[index])) options[argv[index].slice(2)] = true;
        else throw new Error(`Opción desconocida: ${argv[index]}`);
    }
    const unknown = (options.jobs ?? []).filter((id) => !JOBS[id]);
    if (unknown.length || options.jobs?.length === 0) throw new Error(`Trabajo desconocido: ${unknown.join(', ') || '(ninguno)'}. Hay: ${Object.keys(JOBS).join(', ')}`);
    options.jobs ??= Object.keys(JOBS);
    // Lo de Windows, aquí; lo de Linux, en la Ubuntu. En Linux no hay Windows.
    options.native = options.jobs.filter((id) => JOBS[id].os.includes(platform));
    options.linux = platform === 'win32' && !options.here && !options['no-linux'] ? options.jobs.filter((id) => JOBS[id].os.includes('linux')) : [];
    return options;
}

/** Descarga con huella una herramienta y devuelve la carpeta de su ejecutable. */
async function installTool(name, base) {
    const [url, sha] = TOOLS[name][process.platform];
    const folder = join(base, `${name}-${sha.slice(0, 12)}`);
    const executable = `${name}${process.platform === 'win32' ? '.exe' : ''}`;
    const find = (at) => {
        const entries = existsSync(at) ? readdirSync(at, { withFileTypes: true }) : [];
        if (entries.some((entry) => entry.isFile() && entry.name === executable)) return at;
        return entries.filter((entry) => entry.isDirectory()).map((entry) => find(join(at, entry.name))).find(Boolean);
    };
    if (find(folder)) return find(folder);
    const response = await fetch(url);
    if (!response.ok) throw new Error(`${name}: ${url} respondió ${response.status}`);
    const data = Buffer.from(await response.arrayBuffer());
    const actual = createHash('sha256').update(data).digest('hex');
    if (actual !== sha) throw new Error(`${name}: la huella no coincide (${actual})`);
    rmSync(folder, { recursive: true, force: true });
    mkdirSync(folder, { recursive: true });
    const archive = join(folder, 'descarga');
    writeFileSync(archive, data);
    // El tar de Windows abre también .zip; el de Git, que puede ir antes, no.
    const tar = process.platform === 'win32' ? join(process.env.SystemRoot, 'System32', 'tar.exe') : 'tar';
    const result = spawnSync(tar, ['-xf', archive, '-C', folder], { stdio: 'inherit', windowsHide: true });
    rmSync(archive);
    const found = find(folder);
    if (result.status !== 0 || !found) throw new Error(`${name}: no se pudo extraer`);
    if (process.platform !== 'win32') chmodSync(join(found, executable), 0o755);
    return found;
}

function must(command, args, options = {}) {
    const result = spawnSync(command, args, { stdio: 'inherit', windowsHide: true, ...options });
    if (result.status !== 0) throw new Error(`${command} ${args.join(' ').slice(0, 120)}: código ${result.status ?? result.error?.message}`);
}

/** Lo que cada trabajo necesita instalado. Devuelve las carpetas para el PATH. */
async function prepare(jobs, base) {
    const wanted = (key) => [...new Set(jobs.flatMap((id) => JOBS[id][key] ?? []))];
    if (process.platform === 'linux' && wanted('apt').length) {
        must('sudo', ['apt-get', 'update', '-qq']);
        must('sudo', ['env', 'DEBIAN_FRONTEND=noninteractive', 'apt-get', 'install', '-y', '-qq', ...wanted('apt')]);
    }
    if (jobs.some((id) => JOBS[id].rust)) {
        must('rustup', ['toolchain', 'install', RUST, '--profile', 'minimal', '--no-self-update', ...wanted('rust').flatMap((name) => ['--component', name])]);
    }
    const folders = [];
    for (const name of wanted('tools')) folders.push(await installTool(name, base));
    return folders;
}

function runStep(command, env, log) {
    return new Promise((done) => {
        const child = spawn(command, { cwd: root, env, shell: true, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
        const file = createWriteStream(log);
        let tail = '';
        for (const stream of [child.stdout, child.stderr]) {
            stream.setEncoding('utf8').on('data', (text) => {
                process.stdout.write(text);
                file.write(text);
                tail = (tail + text).slice(-6000);
            });
        }
        child.on('error', (error) => { tail += error.message; });
        child.on('close', (code) => { file.end(); done({ code: code ?? 1, tail }); });
    });
}

const clock = (ms) => `${Math.floor(ms / 60000)} min ${Math.round((ms % 60000) / 1000)} s`;

export async function runJobs(jobs, { folders = [], logs, execute = runStep }) {
    const rows = [];
    for (const id of jobs) {
        const job = JOBS[id];
        const env = { ...process.env, ...job.env, CI: 'true', RUSTUP_TOOLCHAIN: RUST, WTERMINAL_REQUIRE_GITHUB_SECURITY_TOOLS: '1', LTERMINAL_REQUIRE_GITHUB_SECURITY_TOOLS: '1' };
        const pathKey = Object.keys(env).find((key) => key.toUpperCase() === 'PATH') ?? 'PATH';
        env[pathKey] = [...folders, env[pathKey]].join(delimiter);
        let blocked = false;
        for (const [index, step] of job.steps.entries()) {
            if (blocked) { rows.push({ id, step: step.name, state: 'sin hacer', ms: 0 }); continue; }
            const command = typeof step.run === 'function' ? step.run() : step.run;
            console.log(process.env.GITHUB_ACTIONS ? `::group::${step.name}` : `\n──── ${job.name} · ${step.name}\n$ ${command.slice(0, 200)}`);
            const started = Date.now();
            const { code, tail } = await execute(command, env, join(logs, `${id}-${index + 1}.log`));
            if (process.env.GITHUB_ACTIONS) console.log('::endgroup::');
            // La anotación se lee en la portada del commit, sin abrir el registro.
            if (code !== 0 && process.env.GITHUB_ACTIONS) {
                const text = tail.replace(/\u001b\[[\d;]*m/g, '').slice(-3000).replaceAll('%', '%25').replaceAll('\r', '').replaceAll('\n', '%0A');
                console.log(`::error title=${step.name}::${text}`);
            }
            rows.push({ id, step: step.name, state: code === 0 ? 'bien' : 'FALLO', ms: Date.now() - started });
            blocked = code !== 0 && step.needed === true;
        }
    }
    return rows;
}

export function summary(rows) {
    return ['| Trabajo | Paso | Resultado | Tiempo |', '| --- | --- | --- | --- |',
        ...rows.map((row) => `| ${JOBS[row.id].name}${row.on ? ` (${row.on})` : ''} | ${row.step} | ${row.state} | ${clock(row.ms)} |`)].join('\n');
}

/** Cada comprobación de check:local, de cuatro en cuatro. Encadenadas con &&, la primera que falla esconde las demás. */
async function runChecks() {
    const { names } = splitChain(JSON.parse(readFileSync(join(root, 'package.json'), 'utf8')).scripts['check:local']);
    const failed = await runScripts(names, { silent: true, report: ({ name, code }) => console.log(`${code === 0 ? '✓' : '✗'} ${name}`) });
    const failures = failed.map(({ name, output }) => `### ${name}\n${output.trim().slice(-2500)}`);
    console.log(`${names.length - failures.length} de ${names.length} comprobaciones bien.${failures.length ? `\n\n${failures.join('\n\n')}` : ''}`);
    if (failures.length || !names.length) process.exitCode = 1;
}

/** Lo que entraría en el commit, en un archivo de Git, sin tocar el índice ni el repositorio. */
function snapshot(base) {
    const work = mkdtempSync(join(tmpdir(), 'github-suite-'));
    try {
        const gitDir = resolve(root, git('rev-parse', '--git-dir')[0]);
        const env = {
            ...process.env,
            GIT_INDEX_FILE: join(work, 'index'),
            GIT_OBJECT_DIRECTORY: join(work, 'objects'),
            GIT_ALTERNATE_OBJECT_DIRECTORIES: join(gitDir, 'objects'),
        };
        mkdirSync(env.GIT_OBJECT_DIRECTORY);
        if (existsSync(join(gitDir, 'index'))) copyFileSync(join(gitDir, 'index'), env.GIT_INDEX_FILE);
        const inside = (...args) => {
            const result = spawnSync('git', args, { cwd: root, env, encoding: 'utf8', windowsHide: true, maxBuffer: 1 << 26 });
            if (result.status !== 0) throw new Error(`git ${args[0]}: ${result.stderr}`);
            return result.stdout.trim();
        };
        inside('add', '-A');
        const commit = inside('-c', 'user.name=suite', '-c', 'user.email=suite@localhost', 'commit-tree', inside('write-tree'), '-m', 'Copia para la suite github');
        const bare = join(work, 'bare.git');
        must('git', ['init', '--quiet', '--bare', bare]);
        writeFileSync(join(bare, 'objects', 'info', 'alternates'), [env.GIT_OBJECT_DIRECTORY, env.GIT_ALTERNATE_OBJECT_DIRECTORIES].map((at) => at.replaceAll('\\', '/')).join('\n'));
        must('git', ['-C', bare, 'update-ref', 'refs/heads/suite', commit]);
        const bundle = join(base, 'commit.bundle');
        must('git', ['-C', bare, 'bundle', 'create', '--quiet', bundle, 'refs/heads/suite']);
        return bundle;
    } finally {
        rmSync(work, { recursive: true, force: true });
    }
}

// Se conserva lo compilado de una vez a otra; todo lo demás se rehace.
const CHECKOUT = ['fetch --quiet --force --depth 1 BUNDLE refs/heads/suite', 'checkout --quiet --force --detach FETCH_HEAD', 'clean -ffdxq -e src-tauri/target -e fuzz/target'];

const wsl = (script, { user = 'runner', input, ...options } = {}) => spawnSync(
    'wsl.exe', ['-d', DISTRO.name, '-u', user, '--cd', '/', '--', 'bash', '-c', script.replaceAll('\r', '')],
    { windowsHide: true, stdio: [input ? 'pipe' : 'ignore', 'inherit', 'inherit'], input, ...options },
);
const hasDistro = () => spawnSync('wsl.exe', ['--list', '--quiet'], { windowsHide: true }).stdout?.toString('utf16le').split(/\r?\n/).includes(DISTRO.name) ?? false;
// Ni el PATH ni los discos de Windows: el equipo de GitHub no los tiene.
const LINUX_ENV = 'env -i HOME=/home/runner USER=runner LOGNAME=runner SHELL=/bin/bash LANG=C.UTF-8 CI=true '
    + 'PATH=/home/runner/.cargo/bin:/opt/node/bin:/opt/pwsh:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin';

function prepareDistro() {
    if (!hasDistro()) {
        const location = process.env.WTERMINAL_CI_LOCATION;
        must('wsl.exe', ['--install', DISTRO.image, '--name', DISTRO.name, '--version', '2', '--no-launch', ...(location ? ['--location', location] : [])]);
    }
    const [url, sha] = TOOLS.node.linux;
    const [pwshUrl, pwshSha] = TOOLS.pwsh.linux;
    const script = `set -eu
export DEBIAN_FRONTEND=noninteractive
printf '[interop]\\nenabled=false\\nappendWindowsPath=false\\n[automount]\\nenabled=false\\n[user]\\ndefault=runner\\n' > /etc/wsl.conf
apt-get update -qq
apt-get install -y -qq build-essential pkg-config libssl-dev curl wget git xz-utils unzip zip file python3 sudo ca-certificates openssh-client xvfb jq libicu-dev >/dev/null
id runner >/dev/null 2>&1 || useradd -m -s /bin/bash runner
echo 'runner ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/runner
if [ "$(/opt/node/bin/node --version 2>/dev/null)" != "v${NODE}" ]; then
    curl -fsSL -o /tmp/node.tar.xz '${url}'
    echo '${sha}  /tmp/node.tar.xz' | sha256sum -c --quiet
    rm -rf /opt/node; mkdir /opt/node
    tar -xJf /tmp/node.tar.xz -C /opt/node --strip-components=1; rm /tmp/node.tar.xz
fi
if ! grep -qsx '${pwshSha}' /opt/pwsh/.huella; then
    curl -fsSL -o /tmp/pwsh.tar.gz '${pwshUrl}'
    echo '${pwshSha}  /tmp/pwsh.tar.gz' | sha256sum -c --quiet
    rm -rf /opt/pwsh; mkdir /opt/pwsh
    tar -xzf /tmp/pwsh.tar.gz -C /opt/pwsh; rm /tmp/pwsh.tar.gz
    chmod 755 /opt/pwsh/pwsh; echo '${pwshSha}' > /opt/pwsh/.huella
fi
sudo -u runner -H bash -c 'test -x ~/.cargo/bin/rustup || curl -fsSL https://sh.rustup.rs | sh -s -- -y --quiet --no-modify-path --profile minimal --default-toolchain ${RUST}'`;
    if (wsl(script, { user: 'root' }).status !== 0) throw new Error('No se pudo preparar la Ubuntu de pruebas.');
    // Para que valga /etc/wsl.conf.
    must('wsl.exe', ['--terminate', DISTRO.name]);
}

function runInDistro(jobs, bundle, logs) {
    const status = wsl('cat > ~/commit.bundle', { input: readFileSync(bundle) }).status
        || wsl(`set -e; cd ~; mkdir -p repo; cd repo; git init --quiet .; ${CHECKOUT.map((step) => `git ${step.replace('BUNDLE', '~/commit.bundle')}`).join('; ')}`).status;
    if (status) throw new Error('No se pudo llevar el código a la Ubuntu de pruebas.');
    wsl(`cd ~/repo; ${LINUX_ENV} node scripts/github-suite.mjs --here --job ${jobs.join(',')}`);
    const copied = wsl('cd ~/repo/artifacts/github-suite/registros && tar -cf - .', { stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 1 << 28 });
    if (copied.status !== 0) throw new Error('La Ubuntu de pruebas no dejó resultado.');
    mkdirSync(logs, { recursive: true });
    must(join(process.env.SystemRoot, 'System32', 'tar.exe'), ['-xf', '-', '-C', logs], { input: copied.stdout, stdio: ['pipe', 'inherit', 'inherit'] });
    return JSON.parse(readFileSync(join(logs, 'resultado.json'), 'utf8')).map((row) => ({ ...row, on: 'Linux' }));
}

const isAdmin = () => spawnSync(join(process.env.SystemRoot, 'System32', 'fltmc.exe'), { stdio: 'ignore', windowsHide: true }).status === 0;

/**
 * El equipo Windows de GitHub ejecuta todo como administrador, y hay pruebas
 * que cambian por eso. Un proceso elevado no hereda el entorno: lo pone un
 * lanzador. Devuelve si pudo ser como administrador.
 */
function runAsAdmin(node, args, options, base) {
    if (isAdmin()) {
        spawnSync(node, args, options);
        return true;
    }
    const launcher = join(base, 'como-administrador.mjs');
    writeFileSync(launcher, `import { spawnSync } from 'node:child_process';\nspawnSync(${JSON.stringify(node)}, ${JSON.stringify(args)}, ${JSON.stringify(options)});\n`);
    console.log('En una ventana de administrador, como en GitHub: Windows puede pedir permiso.');
    const quote = (text) => `'${text.replaceAll("'", "''")}'`;
    const started = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command',
        `$ErrorActionPreference = 'Stop'; $p = Start-Process -FilePath ${quote(node)} -ArgumentList ${quote(`"${launcher}"`)} -Verb RunAs -WindowStyle Minimized -PassThru; $p.WaitForExit()`],
    { stdio: 'inherit', windowsHide: true });
    if (started.status === 0) return true;
    console.log('Sin permiso de administrador: se hace sin él, y algún resultado puede cambiar en GitHub.');
    spawnSync(node, args, options);
    return false;
}

/** Aquí mismo, pero en la copia limpia y con un perfil de usuario vacío. */
async function runInCopy(jobs, bundle, base, logs) {
    const copy = join(base, 'repo');
    const home = join(base, 'usuario');
    mkdirSync(copy, { recursive: true });
    must('git', ['-C', copy, 'init', '--quiet']);
    for (const step of CHECKOUT) must('git', ['-C', copy, ...step.split(' ').map((word) => (word === 'BUNDLE' ? bundle : word))]);
    rmSync(home, { recursive: true, force: true });
    const windows = process.platform === 'win32';
    const node = windows ? await installTool('node', join(base, 'herramientas')) : join(process.execPath, '..');
    const where = (name) => {
        const found = spawnSync(windows ? 'where.exe' : 'which', [name], { encoding: 'utf8', windowsHide: true }).stdout?.split(/\r?\n/)[0];
        return found ? [join(found, '..')] : [];
    };
    const cargoHome = process.env.CARGO_HOME ?? where('rustup').map((at) => join(at, '..')).find((at) => existsSync(join(at, 'bin'))) ?? join(homedir(), '.cargo');
    const rustupHome = spawnSync('rustup', ['show', 'home'], { encoding: 'utf8', windowsHide: true }).stdout?.trim();
    let admin = true;
    const env = { CI: 'true', CARGO_HOME: cargoHome, RUSTUP_HOME: rustupHome || join(homedir(), '.rustup'), HOME: home };
    if (windows) {
        for (const key of ['SystemRoot', 'SystemDrive', 'windir', 'ComSpec', 'PATHEXT', 'ProgramData', 'ProgramFiles', 'ProgramFiles(x86)', 'ProgramW6432',
            'CommonProgramFiles', 'CommonProgramFiles(x86)', 'NUMBER_OF_PROCESSORS', 'PROCESSOR_ARCHITECTURE', 'OS', 'USERNAME', 'USERDOMAIN', 'COMPUTERNAME', 'PUBLIC']) {
            if (process.env[key]) env[key] = process.env[key];
        }
        Object.assign(env, {
            USERPROFILE: home,
            APPDATA: join(home, 'AppData', 'Roaming'),
            LOCALAPPDATA: join(home, 'AppData', 'Local'),
            TEMP: join(home, 'AppData', 'Local', 'Temp'),
            TMP: join(home, 'AppData', 'Local', 'Temp'),
        });
        for (const key of ['APPDATA', 'TEMP']) mkdirSync(env[key], { recursive: true });
        // En GitHub, TEMP llega con el nombre corto (C:\Users\RUNNER~1\…).
        const short = spawnSync('cmd.exe', ['/d', '/c', `for %I in ("${env.TEMP}") do @echo %~sI`], { encoding: 'utf8', windowsHide: true, windowsVerbatimArguments: true }).stdout?.trim();
        if (short && existsSync(short)) env.TEMP = env.TMP = short;
        const system = join(process.env.SystemRoot, 'System32');
        env.Path = [node, ...where('git'), join(cargoHome, 'bin'), system, process.env.SystemRoot, join(system, 'Wbem'), join(system, 'WindowsPowerShell', 'v1.0'), join(system, 'OpenSSH')].join(delimiter);
    } else {
        mkdirSync(home, { recursive: true });
        env.PATH = [node, join(cargoHome, 'bin'), '/usr/local/bin', '/usr/bin', '/bin', '/usr/sbin', '/sbin'].join(delimiter);
        env.LANG = 'C.UTF-8';
    }
    const args = ['scripts/github-suite.mjs', '--here', '--job', jobs.join(',')];
    const options = { cwd: copy, env, stdio: 'inherit', windowsHide: true };
    if (windows) admin = runAsAdmin(join(node, 'node.exe'), args, options, base);
    else spawnSync(process.execPath, args, options);
    const from = join(copy, 'artifacts', 'github-suite', 'registros');
    if (!existsSync(join(from, 'resultado.json'))) throw new Error('La copia limpia no dejó resultado.');
    mkdirSync(logs, { recursive: true });
    for (const file of readdirSync(from)) copyFileSync(join(from, file), join(logs, file));
    return JSON.parse(readFileSync(join(logs, 'resultado.json'), 'utf8')).map((row) => ({ ...row, on: !windows ? 'Linux' : admin ? 'Windows' : 'Windows, sin administrador' }));
}

async function main() {
    const options = parseGithubArgs(process.argv.slice(2));
    if (options.checks) return runChecks();
    if (options.list) {
        for (const [id, job] of Object.entries(JOBS)) console.log(`${id}: ${job.name} (${job.os.map((os) => (os === 'win32' ? 'Windows' : 'Linux')).join(' y ')})\n${job.steps.map((step) => `    ${step.name}`).join('\n')}`);
        return;
    }
    const base = process.env.WTERMINAL_CI_DIR && !options.here ? resolve(process.env.WTERMINAL_CI_DIR) : join(root, 'artifacts', 'github-suite');
    const logs = join(base, 'registros');
    mkdirSync(base, { recursive: true });
    if (options.here) {
        rmSync(logs, { recursive: true, force: true });
        mkdirSync(logs, { recursive: true });
        const rows = await runJobs(options.native, { folders: await prepare(options.native, join(base, 'herramientas')), logs });
        writeFileSync(join(logs, 'resultado.json'), JSON.stringify(rows));
        if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${summary(rows)}\n`);
        if (!rows.length || rows.some((row) => row.state !== 'bien')) process.exitCode = 1;
        return;
    }
    if (options.prepare || (options.linux.length && !hasDistro())) prepareDistro();
    if (options.prepare) return;
    rmSync(logs, { recursive: true, force: true });
    const bundle = snapshot(base);
    const rows = [];
    if (options.native.length) rows.push(...await runInCopy(options.native, bundle, base, join(logs, 'aqui')));
    if (options.linux.length) rows.push(...runInDistro(options.linux, bundle, join(logs, 'linux')));
    const bad = rows.filter((row) => row.state !== 'bien');
    writeFileSync(join(base, 'resumen.md'), `${summary(rows)}\n`);
    console.log(`\n${summary(rows)}\n\n${bad.length ? `NO pasaría en GitHub: ${bad.length} de ${rows.length} pasos` : `Pasaría en GitHub: ${rows.length} pasos bien`}. Registros: ${logs}`);
    if (bad.length || !rows.length) process.exitCode = 1;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
