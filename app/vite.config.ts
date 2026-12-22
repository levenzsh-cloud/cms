import inertia from '@inertiajs/vite';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins } from 'vite-plus';
import path from 'node:path';

export default defineConfig(({ isSsrBuild }) => ({
    lint: {
        ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**'],
        options: { denyWarnings: true, typeAware: true, typeCheck: true },
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        ignorePatterns: ['**/*.md', 'resources/views/**'],
    },
    resolve: { alias: { '@': path.resolve(__dirname, 'resources/js') } },
    plugins: lazyPlugins(() => [
        laravel({
            input: 'resources/js/app.tsx',
            refresh: ['resources/views/**'],
            detectTls: false,
        }),
        inertia(),
        react(),
        tailwindcss(),
    ]),
    ssr: isSsrBuild ? { noExternal: true } : undefined,
    build: {
        chunkSizeWarningLimit: 600,
        rollupOptions: {
            output: {
                // 供应商分包：React/Radix/图标独立缓存，业务代码更新不失效
                manualChunks(id: string) {
                    if (!id.includes('node_modules')) return undefined;
                    if (/node_modules\/(react|react-dom|scheduler)\//.test(id)) return 'vendor-react';
                    if (id.includes('@radix-ui')) return 'vendor-radix';
                    if (id.includes('lucide-react')) return 'vendor-icons';
                    if (id.includes('@inertiajs')) return 'vendor-inertia';
                    if (id.includes('yjs') || id.includes('lib0')) return 'vendor-yjs';
                    return 'vendor';
                },
            },
        },
    },
    server: {
        host: 'localhost',
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
}));
