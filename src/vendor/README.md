# vendor — 앱에 넣은 JS/CSS 라이브러리

직접 고치지 않는다. 앱 실행 중에는 인터넷에서 아무것도 받지 않는다. 2026-12-08에 jsDelivr(npm 미러)에서 아래 버전을 한 번 내려받아 넣었다.

| 라이브러리 | 버전 | 라이선스 | 내려받은 곳 |
|---|---|---|---|
| KaTeX | 0.19.1 | MIT | npm/katex@0.19.1/dist (js, css, woff2 글꼴만. CSS의 woff·ttf 항목은 파일이 없어도 woff2를 쓰므로 무방) |
| highlight.js | 11.12.0 | BSD-3-Clause | npm/@highlightjs/cdn-assets@11.12.0 (공용 언어 묶음 + languages/powershell). 테마 github·github-dark를 합쳐 hljs-theme.css(어두운 쪽은 prefers-color-scheme) |
| Mermaid | 12.4.1 | MIT | npm/mermaid@12.4.1/dist/mermaid.min.js |

파일 크기와 SHA-256(다시 받았을 때 같은지 확인용; hljs-theme.css는 직접 합친 파일):

hljs-theme.css 만드는 법(2026-12-08 백업에서 복원할 때 다시 만듦. 처음 파일은 2168바이트였고 바이트까지 같게 되살리지 못함): `styles/github.min.css`와 `styles/github-dark.min.css`(같은 버전)에서 `/*! ... */` 주석을 지우고, `밝은 테마 + 줄바꿈 + "@media (prefers-color-scheme: dark) {" + 줄바꿈 + 어두운 테마 + 줄바꿈 + "}" + 줄바꿈` 순서로 잇는다.

| 파일 | 바이트 | SHA-256 |
|---|---|---|
| hljs/highlight.min.js | 129254 | 8ab71eb09c51f501e5e25157d9cff100e46cc29bcbfc744d0b746d451fca7f53 |
| hljs/languages/powershell.min.js | 4448 | fc298b3e0db362e531e6d58988b7a78f83da19df6b5d74db75bc961b2bfbfd3d |
| hljs-theme.css | 2167 | a81bf1f0e12b89ccb926667ab1a616c9eca5490db6e9567fa4cd4f0a4781d8ec |
| katex/fonts/KaTeX_AMS-Regular.woff2 | 28076 | 0cdd387c9590a1a9f9794560022dbb59654a7d86f187aa0c81495ad42d3a7308 |
| katex/fonts/KaTeX_Caligraphic-Bold.woff2 | 6912 | de7701e42cf1f4cf0b766c03fb27977207eee2f4fd5d76fa82188406da43ea4c |
| katex/fonts/KaTeX_Caligraphic-Regular.woff2 | 6908 | 5d53e70ad607c2352162dec9e0923fb54ecdafaccbf604cd8dcf7d00facb989b |
| katex/fonts/KaTeX_Fraktur-Bold.woff2 | 11348 | 74444efd593c005e3f4573b44524704c0af0a937fe911cca9e94068d0d140d3f |
| katex/fonts/KaTeX_Fraktur-Regular.woff2 | 11316 | 51814d270d06ff0255dba0799994fa4d8c84d11f09951d47595f4abb1f3602dc |
| katex/fonts/KaTeX_Main-Bold.woff2 | 25324 | 0f60d1b897938ec918c8ce073092411baf9438f6739465693ff18b0f9d20b021 |
| katex/fonts/KaTeX_Main-BoldItalic.woff2 | 16780 | 99cd42a3c072d918f2f44984a807cf7aa16e13545fd0875fc07c6c65f99e715b |
| katex/fonts/KaTeX_Main-Italic.woff2 | 16988 | 97479ca6cce906abc961ecac96faa5f9ca2e61b8e7670d475826bcdee9a7c267 |
| katex/fonts/KaTeX_Main-Regular.woff2 | 26272 | c2342cd8b869e01752a9321dc17213fc40d4d04c79688c1d43f2cf316abd7866 |
| katex/fonts/KaTeX_Math-BoldItalic.woff2 | 16400 | dc47344dbb6cb5b655c8460d561f4df5f501b90c804ad3c6cec65fe322351ab1 |
| katex/fonts/KaTeX_Math-Italic.woff2 | 16440 | 7af58c5ec8f132a2ddde9027c6d7814decce4d3b822a11192a42a20e2e973264 |
| katex/fonts/KaTeX_SansSerif-Bold.woff2 | 12216 | e99ae51144bf1232efcc1bfe5add36262c6866b0faab24fa75740e1b98577a62 |
| katex/fonts/KaTeX_SansSerif-Italic.woff2 | 12028 | 00b26ac825e2095056396e0553b8ac26d3f8ad158c3826e28b4c45b385c4714a |
| katex/fonts/KaTeX_SansSerif-Regular.woff2 | 10344 | 68e8c73ef42afd3ccec58bf0fba302cce448938e7fc020a5e31f8a952eee1342 |
| katex/fonts/KaTeX_Script-Regular.woff2 | 9644 | 036d4e95149b69ff9bcc0cd55771efeb25ffa3947293e69acd78d5ac328c684b |
| katex/fonts/KaTeX_Size1-Regular.woff2 | 5468 | 6b47c40166b6dbe21a5dfca7718413f2147fd2399be1ba605d8ad39cedf25dfe |
| katex/fonts/KaTeX_Size2-Regular.woff2 | 5208 | d04c54219f9eaec6d4d4fd42dfb28785975a4794d6b2fc71e566b9cd6db842dd |
| katex/fonts/KaTeX_Size3-Regular.woff2 | 3624 | 73d591271b1604960cb10bb90fee021670af7297017e0e98480b332d11f51995 |
| katex/fonts/KaTeX_Size4-Regular.woff2 | 4928 | a4af7d414440a1c1790825cfb700cf9cf43b0f2c4b04f0ebc523011ad9853ec0 |
| katex/fonts/KaTeX_Typewriter-Regular.woff2 | 13568 | 71d517d67827787cfabdf186914cc3358eda539e37931941f2b2fd4a21f68c0b |
| katex/katex.min.css | 24793 | 00e0b094171b07f58422075f469b4feac2b2f7bce1aeec943c08da4d697f4dcf |
| katex/katex.min.js | 273081 | fa140498b8cfc8302cbe5e7cb1bdbc1f952bc38b3fa258ede09e73edbf9a74bc |
| mermaid/mermaid.min.js | 5757583 | 9b5293fd4b93ee841010d1089147c585d2a29a7f9605070d2a0d8d3c32f90820 |
