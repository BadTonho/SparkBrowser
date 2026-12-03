# Spark 0.2.0

## Novas funcionalidades

- Adicionado suporte para definir o Spark como navegador padrão no Windows e no Linux: o Spark agora se registra para links `http` e `https` (via hooks NSIS / registro `HKCU` no Windows e `.desktop` / `xdg-settings` no Linux), abre links externos recebidos pela linha de comando em uma nova aba (inclusive encaminhando a partir do seletor de perfis) e adiciona o controle **Navegador padrão** em *Configurações → Pesquisa e Navegação*.
- Agora é possível reportar erros sem conta no GitHub: **Enviar erro** oferece um **Formulário** anônimo que vai para o desenvolvedor, além de abrir uma issue pública no **GitHub**. Os dois abrem com o relato preenchido para você revisar antes de enviar.
- Envio automático de erros opcional, desligado por padrão: ative pelo convite mostrado junto do primeiro erro ou em *Configurações → Privacidade e segurança → Diagnóstico*. Endereços e e-mails são removidos antes do envio, e janelas privadas nunca enviam.

## Correções

- O cartão de aviso de erro agora aparece por cima da página, no canto inferior direito. Antes a página era desenhada sobre ele, e os erros podiam passar despercebidos.
- Erros ocorridos enquanto o Spark ainda abria, como o aviso de que ele não fechou normalmente, não se perdem mais.
