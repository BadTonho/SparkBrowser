# Menu do ícone na barra de tarefas

[English](../../en/features/taskbar-menu.md)

Clicar com o botão direito no ícone do Spark na barra de tarefas do Windows (aberto ou fixado) mostra uma lista de atalhos:

| Seção | O que mostra | Ao clicar |
| --- | --- | --- |
| **Mais visitados** | Até 5 endereços da web mais visitados nos últimos 90 dias | Abre a página em uma nova aba |
| **Fechadas recentemente** | Até 3 das últimas [abas fechadas](./closed-tabs.md) | Abre o endereço em uma nova aba |
| **Tarefas** | **Nova janela** e **Nova janela privada** | Abre a janela |

Com o Spark já aberto, a página ou a janela abre nele. Com ele fechado:

- **Nova janela** e um site iniciam o Spark normalmente; o site abre depois em uma nova aba.
- **Nova janela privada** abre apenas a [janela privada](./private-window.md). Se o perfil tiver [bloqueio do app](./app-lock.md), o Spark inicia primeiro com a tela de bloqueio e abre a janela privada depois que ela for respondida.

Pedidos que chegam com o perfil bloqueado esperam o desbloqueio.

Os textos seguem o idioma da interface (inglês ou português). O Windows decide quantas entradas cabem, e as entradas removidas com **Remover desta lista** continuam removidas. Se os itens abertos recentemente estiverem desativados nas configurações do Windows, só as tarefas aparecem.

## Privacidade

Os sites deste menu ficam visíveis sem abrir o Spark, por isso eles não aparecem quando:

- **Configurações > Privacidade e segurança > Sites no menu do ícone da barra de tarefas** está desativado (vem ativado);
- o perfil tem bloqueio do app, mesmo enquanto está desbloqueado;
- a retenção do histórico está em **Nunca salvar**.

As tarefas sempre permanecem. Limpar ou excluir o histórico e limpar as abas fechadas refazem o menu. Só o perfil **Padrão** publica sites, e os atalhos sempre abrem esse perfil. [Outros perfis](./profiles.md), janelas privadas e o seletor de perfis nunca alteram o menu. Abas privadas e efêmeras nunca chegam a ele.

## Linux

O Linux não tem um padrão comum para listas que mudam, então os pacotes `deb` e `rpm` apenas adicionam as ações fixas **Nova janela** e **Nova janela privada** (`src-tauri/resources/linux/spark.desktop`). Elas aparecem ou não conforme o ambiente gráfico. Um AppImage não as registra.

## Implementação

- Argumentos de inicialização: `--new-window`, `--new-private-window` e `--open-url <url>` (`launch_action.rs`). Só são aceitos endereços `http` e `https` sem credenciais, tanto na linha de comando quanto quando chegam de um segundo processo.
- Um segundo processo envia o pedido ao que está em execução pela ligação entre instâncias (`instance_link.rs`, ver [janelas](./windows.md)), autenticado pelo token dela.
- Todos os processos do Spark definem o mesmo Application User Model ID (o identificador do pacote, que o instalador também grava nos atalhos), então todas as janelas se agrupam em um único ícone. Builds de desenvolvimento acrescentam `.dev` e mantêm um menu separado.
- `taskbar/` monta a lista em uma thread própria, com seu próprio apartamento COM, nunca na thread da interface. Ela copia os dados, solta o lock do banco e só então chama `ICustomDestinationList`. As mudanças são agrupadas por dois segundos, e um menu sem alterações não é refeito. As falhas vão para o [registro de erros](./error-log.md) como `taskbar`.
- Os ícones dos sites vêm do cache local de ícones e são gravados como arquivos `.ico` em `jump-list-icons`, dentro da pasta de dados. Só os ícones em uso são mantidos.
- As entradas removidas são lembradas como resumos (hashes) dos argumentos do atalho, então nenhum endereço é guardado para elas.

## Limites

- Uma mudança feita menos de dois segundos antes de o Spark fechar chega ao menu na próxima inicialização.
- Os testes nativos nunca publicam um menu.
