# Configurações de privacidade e segurança

A categoria **Privacidade e segurança** reúne o histórico de navegação local, as permissões de sites, o comportamento de pop-ups, o escudo contra rastreadores e a proteção de navegação segura disponível.

Ela é dividida em categorias com título: **Privacidade de rede** (DNS sobre HTTPS, modo somente HTTPS), **Histórico local** (exclusão e retenção), **Navegação segura** (SmartScreen), **Escudo de privacidade** (o escudo com seus sites excluídos, listas avançadas, pop-ups) e **Rastreamento** (Global Privacy Control e remoção de parâmetros de rastreamento, cada um com seus sites excluídos), seguidas de **Permissões de sites**. Cada opção é um cartão; os sites excluídos são adicionados num campo dentro do cartão da opção e listados como etiquetas removíveis.

## Histórico de navegação local

A ação **Apagar histórico de navegação local** remove o histórico de navegação do perfil do Spark e o cache de ícones dos sites recentes. Ela não apaga cookies, armazenamento dos sites, cache do navegador nem downloads.

A retenção automática do histórico começa em **3 meses**. Escolha 1, 3, 6 ou 12 meses, ou **Sempre** para manter o histórico sem expiração automática. Os registros vencidos são removidos ao registrar uma visita, quando a preferência de retenção muda e ao iniciar o navegador.

**Nunca salvar** impede o registro de novas visitas, inclusive as pendentes quando a configuração muda. O histórico anterior permanece disponível até ser apagado manualmente ou expirar por outra opção de retenção. A preferência é mantida após reiniciar.

No Windows, a opção **Sites no menu do ícone da barra de tarefas** (ativada por padrão, só no perfil Padrão) controla se o [menu do ícone na barra de tarefas](./taskbar-menu.md) lista os sites mais visitados e as abas fechadas recentemente. Eles também não aparecem com bloqueio do app ou com **Nunca salvar**.

## Navegação segura

No Windows, a configuração do Microsoft Defender SmartScreen controla a verificação de reputação do WebView2 e fica ativada por padrão quando o runtime oferece suporte. O WebView2 pode enviar URLs e informações relacionadas à Microsoft para verificar a reputação de uma página. As políticas do Windows ou da organização podem prevalecer sobre a configuração do navegador. Consulte a [documentação de privacidade de dados do WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/data-privacy?tabs=dotnetcsharp), da Microsoft.

Esse controle não está disponível no Linux nem em runtimes do WebView2 para Windows que não exponham a configuração necessária. O Spark não substitui nem simula essa proteção em plataformas sem suporte.

## Diagnóstico

**Enviar relatórios de erro automaticamente** vem desligado. O que é enviado, os limites e quando nunca há envio estão descritos em [Log de erros e avisos de erro](error-log.md#envio-automático).

## Privacidade de rede

O modo somente HTTPS e o DNS sobre HTTPS vêm desligados; a sessão Tor está adiada e não aparece. Veja [Privacidade de rede](network-privacy.md).

## Proteção de sites

A configuração de pop-ups controla se páginas web podem abrir destinos HTTP ou HTTPS em novas guias do Spark. Ela começa desativada para preservar o comportamento atual de bloqueio do navegador. A janela de picture-in-picture do próprio Spark é tratada separadamente e continua disponível quando pop-ups de páginas estão desativados.

O escudo contra rastreadores e as decisões salvas de permissões de sites também ficam nesta categoria. As permissões de sites abrangem os tipos de permissão expostos pela plataforma e pelo runtime do navegador atual.

O painel **Proteção** exibe controles por site para o domínio ativo (proteções ativadas/desativadas para o site, contador por site, bloqueio de rastreadores e anúncios, bloqueio de scripts, bloqueio de impressões digitais, bloqueio de cookies de terceiros ou todos, limpeza automática de cookies ao fechar o site e **Auto skip ads** no YouTube), além de atalhos diretos para **Listas de filtros** (EasyList, EasyPrivacy e NoCoin) e **Configurações globais**. Todas as escolhas por site e globais são mantidas após reiniciar.
