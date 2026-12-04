# Testes: extensões

[English](../../en/testing/extensions.md) · [Índice, marcas e ambientes](README.md)

As extensões rodam no WebView2 e só estão disponíveis no Windows. No Linux ainda não são suportadas ([plano](../architecture/linux-extensions-guide.md)), então toda marca do Linux fica ⬜ até esse trabalho existir.

| Funcionalidade | Windows | Linux | Cenários | Commit (Windows) |
|---|---|---|---|---|
| ID da Chrome Web Store mantido após a instalação (`key` do pacote no manifest) e pasta estável para arquivos e pastas escolhidas | 🟡 0.2.0 | ⬜ | Testes Rust em `extensions::*` | Alterações locais sobre `12464b5` |

- **ID da loja mantido no Windows**: 2026-12-03, 0.2.0 em desenvolvimento, alterações locais sobre `12464b5`, W-auto. Os testes Rust conferiram que a chave gravada no manifest devolve o ID do pacote, que uma chave já presente no manifest de um pacote é substituída e que só pastas da loja entram no backup como extensões da loja. Os testes opcionais com rede baixaram um pacote real da loja (`ddkjiahejlhfcafbddmgiahcphecmpfh`), verificaram, extraíram e calcularam o ID da loja a partir da chave gravada. Falta: observar no aplicativo que o WebView2 informa o ID da loja para uma extensão instalada.
