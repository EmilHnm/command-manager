import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';
import { fileURLToPath, URL } from 'node:url';
import pkg from './package.json';
const tauriDebug = !!(process.env.TAURI_ENV_DEBUG || process.env.TAURI_DEBUG);
export default defineConfig({
    plugins: [vue()],
    define: {
        __APP_VERSION__: JSON.stringify(pkg.version),
    },
    resolve: {
        alias: {
            '@': fileURLToPath(new URL('./src', import.meta.url)),
        },
    },
    envPrefix: ['VITE_', 'TAURI_ENV_', 'TAURI_'],
    clearScreen: false,
    server: {
        port: 5173,
        strictPort: true,
        host: '0.0.0.0',
        watch: { ignored: ['**/src-tauri/**'] },
    },
    build: {
        // Not safari13: lowering xterm's `let r; f(r ||= {})` for it, esbuild
        // drops the `let` and the assignment throws in strict mode. That throw
        // happens inside xterm's DECRQM handler (`CSI ? 2026 $ p`, sent by agy
        // and other TUIs) and leaves the terminal's write queue stuck for good.
        target: ['es2021', 'chrome100', 'safari14'],
        minify: tauriDebug ? false : 'esbuild',
        sourcemap: tauriDebug,
    },
});
