# Spark 0.2.0

## Novas funcionalidades

- Adicionado suporte para definir o Spark como navegador padrão no Windows e no Linux: o Spark agora se registra para links `http` e `https` (via hooks NSIS / registro `HKCU` no Windows e `.desktop` / `xdg-settings` no Linux), abre links externos recebidos pela linha de comando em uma nova aba (inclusive encaminhando a partir do seletor de perfis) e adiciona o controle **Navegador padrão** em *Configurações → Pesquisa e Navegação*.
