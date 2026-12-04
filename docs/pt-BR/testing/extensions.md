# Testes: extensões

[English](../../en/testing/extensions.md) · [Índice, marcas e ambientes](README.md)

As extensões rodam no WebView2 e só estão disponíveis no Windows. No Linux ainda não são suportadas ([plano](../architecture/linux-extensions-guide.md)), então toda marca do Linux fica ⬜ até esse trabalho existir.

| Funcionalidade | Windows | Linux | Cenários | Commit (Windows) |
|---|---|---|---|---|
| ID da Chrome Web Store mantido após a instalação (`key` do pacote no manifest) e pasta estável para arquivos e pastas escolhidas | ✅ 0.2.0 | ⬜ | `extensions`, testes Rust em `extensions::*` | Alterações locais sobre `46c0fb9` |
| Popup da ação em janela própria: página `chrome-extension://` com as APIs e o armazenamento da extensão, no tamanho do conteúdo | 🟡 0.2.0 | ⬜ | `extensions` | Alterações locais sobre `46c0fb9` |

- **ID da loja mantido no Windows**: 2026-12-03, 0.2.0 em desenvolvimento, alterações locais sobre `12464b5`, W-auto. Os testes Rust conferiram que a chave gravada no manifest devolve o ID do pacote, que uma chave já presente no manifest de um pacote é substituída e que só pastas da loja entram no backup como extensões da loja. Os testes opcionais com rede baixaram um pacote real da loja (`ddkjiahejlhfcafbddmgiahcphecmpfh`), verificaram, extraíram e calcularam o ID da loja a partir da chave gravada. Na mesma data, o cenário nativo `extensions` (W-nativo, build `fast`, alterações locais sobre `46c0fb9`) instalou uma extensão descompactada cujo manifest tem `key` e observou que o WebView2 deu a ela o ID calculado a partir dessa chave.
- **Popup da ação no Windows**: 2026-12-03, 0.2.0 em desenvolvimento, alterações locais sobre `46c0fb9`, W-nativo. O cenário `extensions` abriu o popup de uma extensão de teste; a página do popup leu e gravou `chrome.storage`, informou `chrome.runtime.id`, e a janela assumiu o tamanho do conteúdo (300 × 220). Testes Rust cobriram os endereços das páginas da extensão, a posição abaixo do botão e os limites de tamanho. Falta: fechar quando outra janela vai para a frente ou quando a página chama `window.close()`, e links do popup abrindo como abas, que não foram observados.
