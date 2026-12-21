# Problema em aberto: a tela dividida pode reabrir com o painel errado em foco

[English](../../../en/testing/open-issues/split-view-focus-after-restart.md)

**Situação:** em aberto, causa não encontrada. Ainda não reproduzido manualmente.
**Encontrado:** 2026-12-21, ao validar a release depois da `0.2.4-beta.2`, no Windows.
**Afeta:** Windows, confirmado pelo teste nativo. Linux não testado.

## O que acontece

1. Um espaço de trabalho tem três abas: A, B e C.
2. A aba C é encaixada à direita, então A fica à esquerda e C à direita.
3. C, no painel da direita, é a aba selecionada.
4. O Spark é fechado normalmente e aberto de novo.

**Esperado:** a tela dividida volta com C selecionada.
**Observado, de forma intermitente:** a tela dividida volta, mas com A, no painel da esquerda, selecionada.

Nenhuma aba, página ou divisão de tela se perde. Só o lado que tem o foco é restaurado errado.

## Como aparece

O cenário nativo `tab-docking` falha ao comparar a divisão de tela antes e depois do reinício ([`tests/native/tab-docking.mjs`](../../../../tests/native/tab-docking.mjs), na verificação de `restart()` depois do passo de encaixe com abas verticais):

```text
tab-docking: AssertionError [ERR_ASSERTION]: Expected values to be strictly deep-equal:
+   focused_tab_id: 'tab-1',
-   focused_tab_id: 'tab-3',
```

Para rodar: `node tools/testing/build-native.mjs` e depois `node tools/testing/native-smoke.mjs --case tab-docking`.

## Evidência de que é uma regressão

O arquivo do cenário não mudou entre `v0.2.4-beta.2` e `99a4f892`. O aplicativo mudou.

| Build | Execuções do `tab-docking` | Resultado |
|---|---|---|
| `v0.2.4-beta.2` (lançada) | 4 | 4 passaram |
| `11537939` | 3 | 1 falhou, 2 passaram |
| `99a4f892` (main na época) | 4 | 3 falharam, 1 passou |

Os commits de arrastar abas `6aa5b407` e `53422e57` vieram depois de `11537939`, então não são a causa. A mudança entrou em um destes commits:

- `7ac6e779` fix(deps): atualização do Vite para 6.4.6
- `f2d13717` sombras de janelas para pop-ups e menus
- `67ea791a` transparência e desfoque da barra de comandos e do fundo
- `7325807a` ações e menus de contexto da barra de comandos
- `11537939` controles de opacidade e desfoque da barra de comandos e da janela

## Dúvida em aberto: bug real ou tempo do teste

O teste fecha o Spark uma fração de segundo depois de encaixar a aba. Uma pessoa raramente faz isso. Duas explicações combinam com a evidência:

1. **Bug real:** o foco é restaurado errado também no uso normal.
2. **Tempo:** alguma mudança deixou o salvamento da aba selecionada um pouco mais lento, e só um fechamento muito rápido depois de encaixar a aba perde esse dado. Usuários raramente veriam isso, mas o encerramento deveria esperar esse salvamento mesmo assim.

## Próximos passos

1. Verificar manualmente: encaixar uma aba à direita, selecioná-la, esperar alguns segundos, fechar e reabrir o Spark. Repetir várias vezes.
2. Achar o commit: compilar `7325807a` e `f2d13717` e rodar o `tab-docking` pelo menos três vezes em cada um, porque a falha é intermitente.
3. Corrigir a causa. Registrar o resultado em [Abas, janelas e sessão](../tabs-and-windows.md) e encerrar esta página.
