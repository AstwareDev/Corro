Vendored, served as static files by the Corro server. Nothing here is loaded from a CDN.

monaco/   Monaco Editor 0.58.0 (MIT), a trimmed bundle: core editor + JSON language only.
          Rebuild: npm i monaco-editor@0.58.0 esbuild in a scratch folder, copy esm/vs/editor/editor.main.js
          to corro.entry.js without the languages/definitions imports, the css/html/typescript/lsp lines, and
          append the JSON register import, then esbuild --bundle --minify --format=iife for the entry,
          editor.worker.js and language/json/json.worker.js (--loader:.ttf=file --asset-names=[name]).
../icons.js  Icon paths from Lucide 1.94.0 (ISC, see LICENSE-lucide.txt), the same set the website uses.
