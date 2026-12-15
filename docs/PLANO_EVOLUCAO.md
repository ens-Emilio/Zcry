# Roadmap do Zcry para Linux

100 propostas para evoluir o fluxo de selecionar algo na tela e transformar a seleção em texto, imagem, resultado de busca ou material reutilizável. O ponto de partida é o Zcry 0.1.1, com Tauri, Rust e Svelte. O [plano de portabilidade](PLAN.md) e o [registro de progresso](../PROGRESS.md) descrevem a base, que já inclui laço, captura, OCR local, leitura de QR, busca, tradução e reconhecimento musical.

A prioridade proposta é reduzir o atrito de quem captura, copia e traduz conteúdo no Linux com frequência. As ondas representam ordem de entrega, sem compromisso de calendário. **P0** indica a primeira entrega proposta, **P1** indica expansão do fluxo principal e **P2** indica investimento condicionado à validação da demanda ou da plataforma.

| Onda | Prioridade | Entrega esperada | Dependências principais |
| --- | --- | --- | --- |
| 1 | P0 | Captura ajustável e recuperável | Overlay e captura existentes |
| 2 | P1 | Imagens prontas para compartilhar | 015 se beneficia de 012 e 013 |
| 3 | P1 | OCR estruturado e reutilizável | 026 depende de 025. 030 depende de 029 |
| 4 | P1 | Tradução comparável e exportável | 032 e 033 dependem de 031. 040 se beneficia de 030 |
| 5 | P1 | Busca com controle de destino | 043 depende de 042. 049 se beneficia de 046 |
| 6 | P1 | Biblioteca local pesquisável | 052 a 060 dependem de 051 |
| 7 | P1 | Fluxos recorrentes e integração com arquivos | 062 e 063 dependem de 061. 069 depende de 051 |
| 8 | P1 | Acessibilidade e configuração por perfil | 079 depende de 078. 071 e 072 podem entrar na onda 1 |
| 9 | P2 | Leitura de códigos e reconhecimento de mídia | 082 depende de 081. 086 a 088 ampliam o fluxo musical existente |
| 10 | P2 | Distribuição e integrações de maior custo | 095 depende de 094. 098 depende de 051 e 097 |

## Onda 1 - Captura precisa

001. **Seleção retangular.** Delimitar um recorte por dois cantos e exibir as dimensões durante o arraste.
002. **Ajuste após a seleção.** Mover a área selecionada e redimensioná-la pelas bordas antes de executar uma ação.
003. **Proporções fixas.** Travar o recorte em 1:1, 4:3 ou 16:9.
004. **Lupa de precisão.** Mostrar os pixels próximos ao cursor durante o ajuste do recorte.
005. **Captura com atraso.** Iniciar a captura após uma contagem regressiva para permitir a abertura de menus.
006. **Repetir região.** Reaplicar o último retângulo ao monitor de origem quando ele estiver disponível.
007. **Captura de janela.** Selecionar uma janela pelo seletor do portal nos ambientes que oferecerem essa opção.
008. **Seletor de monitor.** Escolher entre telas disponibilizadas pelo portal e identificar a tela ativa na interface.
009. **Diagnóstico de captura.** Exibir backend, estado da autorização e motivo da falha, com ação para reconectar.
010. **Ajuste por teclado.** Mover a seleção e ajustar suas bordas em incrementos de pixel.

## Onda 2 - Edição e exportação de imagens

011. **Anotações vetoriais.** Inserir setas e formas que possam ser reposicionadas antes de exportar.
012. **Máscara opaca.** Cobrir regiões na imagem exportada com pixels opacos, descartando os pixels originais do arquivo final.
013. **Detecção local de dados pessoais.** Sugerir máscaras para e-mails, telefones e outros padrões reconhecidos pelo OCR, com revisão manual.
014. **Marcadores numerados.** Inserir números sequenciais para ilustrar passos em uma captura.
015. **Revisão de conteúdo para envio.** Pré-visualizar a imagem final com as anotações e máscaras aplicadas antes de exportar ou enviar.
016. **Giro e espelhamento.** Corrigir a orientação do recorte antes do OCR ou da exportação.
017. **Exportação com formato selecionável.** Salvar como PNG, JPEG ou WebP e ajustar a qualidade quando aplicável.
018. **Exportação em PDF.** Salvar o recorte como página com tamanho e margens selecionáveis.
019. **Modelo de nome de arquivo.** Gerar nomes com data, hora, dimensões e contador.
020. **Comparação de edições.** Alternar entre o recorte original e o resultado dentro do editor.

## Onda 3 - OCR e extração de dados

021. **Idiomas do OCR por captura.** Escolher idiomas instalados no momento do reconhecimento.
022. **Gerenciador de idiomas do OCR.** Identificar pacotes disponíveis localmente e orientar a instalação dos ausentes.
023. **Pré-processamento de texto.** Aplicar contraste, limiarização ou inversão ao insumo do OCR.
024. **Correção de inclinação.** Alinhar linhas de texto inclinadas antes do reconhecimento.
025. **Extração de tabelas.** Reconstruir linhas e colunas e revisar a grade antes de copiá-la.
026. **Exportação de tabelas.** Salvar a grade revisada como CSV ou TSV.
027. **Cópia de código.** Preservar indentação e quebras de linha ao copiar um bloco reconhecido.
028. **Revisão por confiança.** Destacar palavras com baixa confiança no OCR e permitir corrigir o texto.
029. **Ordem de leitura editável.** Reordenar blocos reconhecidos em documentos com colunas.
030. **PDF pesquisável.** Incluir uma camada de texto alinhada à imagem da captura.

## Onda 4 - Tradução e leitura

031. **Comparação bilíngue.** Mostrar original e tradução em painéis alinhados por segmento.
032. **Glossário pessoal.** Aplicar termos preferidos aos segmentos traduzidos e indicar quais regras foram usadas.
033. **Memória local de traduções.** Reaproveitar segmentos revisados para o mesmo par de idiomas.
034. **Idioma de origem manual.** Corrigir a detecção automática antes de traduzir.
035. **Tradução por trecho.** Retraduzir um parágrafo selecionado sem repetir o restante.
036. **Tradução offline.** Traduzir com um pacote de idiomas previamente instalado e indicar sua disponibilidade.
037. **Leitura em voz alta.** Ler texto reconhecido ou traduzido com uma voz disponível no sistema.
038. **Idioma por aplicativo.** Aplicar um destino preferido quando a origem puder ser identificada pelo ambiente Linux.
039. **Edição de tradução sobre a imagem.** Corrigir e reposicionar os blocos de texto traduzido antes de exportar.
040. **Exportação bilíngue.** Gerar PDF com a captura original e o texto traduzido selecionável.

## Onda 5 - Busca e controle de dados enviados

041. **Consulta editável.** Revisar a seleção de texto e reformular a consulta antes de abrir o buscador.
042. **Buscador de texto personalizado.** Cadastrar um modelo de URL que receba a consulta codificada.
043. **Busca em múltiplos destinos.** Selecionar provedores e abrir cada busca a partir de uma confirmação explícita.
044. **Busca restrita a um domínio.** Aplicar um site escolhido aos provedores que aceitam esse filtro.
045. **Busca visual com contexto.** Enviar uma imagem e uma descrição opcional a provedores compatíveis.
046. **Detalhes de compartilhamento.** Mostrar o destino e o tipo de dado enviado por cada ação, incluindo intermediários.
047. **Provedor visual auto-hospedado.** Configurar uma URL documentada para receber imagens e devolver links de resultados.
048. **Resultados locais semelhantes.** Encontrar capturas parecidas na biblioteca usando comparação de imagens no dispositivo. Depende de 051.
049. **Política por provedor.** Bloquear destinos específicos ou exigir confirmação adicional antes de enviar conteúdo.
050. **Pesquisa por trecho literal.** Enviar uma frase com a sintaxe de correspondência exata do buscador escolhido.

## Onda 6 - Biblioteca local

051. **Histórico opcional de capturas.** Salvar capturas localmente quando o usuário ativar a função.
052. **Busca no histórico por OCR.** Encontrar capturas por palavras presentes no texto reconhecido.
053. **Etiquetas.** Adicionar e filtrar etiquetas em capturas individuais ou selecionadas em lote.
054. **Coleções ordenáveis.** Agrupar capturas de um projeto e ordenar os itens manualmente.
055. **Favoritos.** Fixar capturas recorrentes para acesso rápido.
056. **Retenção configurável.** Remover itens por idade ou limite de armazenamento segundo a regra escolhida.
057. **Detecção de duplicatas exatas.** Avisar quando a biblioteca já contém uma cópia idêntica.
058. **Lixeira da biblioteca.** Restaurar exclusões recentes dentro de um período definido.
059. **Backup e restauração da biblioteca.** Exportar e recuperar imagens e metadados em um arquivo portátil.
060. **Reabrir no editor.** Usar uma captura arquivada como ponto de partida para uma nova edição.

## Onda 7 - Fluxos recorrentes

061. **Ações rápidas configuráveis.** Associar um atalho a uma ação como copiar imagem, salvar recorte ou copiar texto.
062. **Receitas de captura.** Definir sequências como capturar, reconhecer texto e copiar o resultado.
063. **Receitas por perfil.** Carregar ações rápidas diferentes para trabalho e estudo. Depende também de 078.
064. **Importação de imagem.** Abrir um arquivo pelo seletor ou por arraste e aplicar as ações de seleção.
065. **Imagem da área de transferência.** Colar uma imagem no editor para recortar ou analisar.
066. **OCR em lote.** Processar uma pasta de imagens com progresso, cancelamento e erro por arquivo.
067. **Temporizador de captura recorrente.** Capturar uma região em intervalos durante uma sessão iniciada pelo usuário, com indicador e botão de parada.
068. **Paleta de comandos.** Encontrar e acionar operações da janela atual pelo teclado.
069. **Exportação em lote de capturas.** Salvar vários itens da biblioteca com a mesma configuração de formato e nomes.
070. **Integração com gerenciador de arquivos.** Abrir uma imagem no Zcry pelo menu de contexto dos gerenciadores compatíveis. Depende de 064.

## Onda 8 - Acessibilidade e personalização

071. **Tema de alto contraste.** Aumentar o contraste do painel, do contorno da seleção e dos indicadores de foco.
072. **Movimento reduzido.** Respeitar a preferência do sistema e oferecer controle local para as animações do overlay.
073. **Escala de interface.** Aumentar textos e alvos de interação conforme preferência do usuário.
074. **Anúncios de seleção.** Comunicar dimensões e mudanças do recorte ao leitor de tela sem interromper a navegação.
075. **Layout configurável da barra.** Reordenar ações e escolher as que ficam visíveis.
076. **Guia interativo de atalhos.** Praticar seleção, ajuste e cópia em uma imagem de exemplo.
077. **Detecção de conflito de teclas.** Explicar falhas no registro dos atalhos e permitir testar outra combinação.
078. **Perfis de configuração.** Alternar conjuntos nomeados de preferências.
079. **Importação e exportação de perfis.** Transferir configurações versionadas entre instalações, excluindo credenciais.
080. **Idiomas da interface.** Selecionar português ou inglês e aplicar idioma, plurais e formatação à interface.

## Onda 9 - Códigos e mídia

081. **Leitura de múltiplos códigos.** Exibir todos os códigos detectados dentro do recorte e permitir selecionar cada resultado.
082. **Prévia estruturada de QR.** Mostrar domínio, contato, evento ou configuração de Wi-Fi antes da ação correspondente.
083. **Leitura de códigos lineares.** Extrair dados de formatos como EAN e UPC, com cópia do valor.
084. **Gerador local de QR.** Converter texto ou URL em QR para copiar ou salvar.
085. **Reconhecimento musical a partir de arquivo.** Identificar um trecho de áudio selecionado em um arquivo local.
086. **Seleção de fonte de áudio.** Escolher qual saída PipeWire monitorar antes de reconhecer uma música.
087. **Marcação de faixas.** Favoritar e etiquetar resultados no histórico musical.
088. **Exportação de histórico musical.** Gerar CSV ou M3U quando os itens contiverem endereços reproduzíveis.
089. **Quadros anteriores de vídeo.** Escolher um quadro recente em um buffer curto, ativado durante a sessão e mantido em memória.
090. **Comparação de quadros.** Colocar duas capturas da mesma região lado a lado para verificar diferenças. Pode reutilizar 006 ou 089.

## Onda 10 - Distribuição e integrações

091. **Pacote Flatpak.** Instalar e executar o Zcry com permissões de captura mediadas pelo portal.
092. **Pacote RPM.** Instalar e remover o Zcry pelo gerenciador de pacotes de distribuições compatíveis.
093. **Inicialização com a sessão.** Habilitar ou desabilitar nas configurações a abertura automática na bandeja.
094. **Interface de comandos local.** Abrir arquivo ou iniciar uma ação do Zcry por comandos documentados com retorno de sucesso ou erro.
095. **Atalhos por D-Bus.** Expor ações nomeadas para integração com lançadores e atalhos do ambiente gráfico.
096. **Exportação para Markdown.** Salvar imagem e OCR em uma nota com links relativos para os anexos.
097. **Pastas de destino nomeadas.** Salvar em diretórios previamente escolhidos, com opção de envio ao destino após revisar a captura.
098. **Biblioteca em pasta sincronizável.** Usar uma pasta escolhida pelo usuário e sinalizar conflitos entre alterações locais.
099. **Captura de documento com perspectiva.** Ajustar quatro cantos de uma página fotografada ou capturada antes de aplicar OCR.
100. **OCR de documentos multipágina.** Ordenar páginas de imagens importadas e gerar um PDF pesquisável. Depende de 030 e 064.

## Ordem de implementação e critérios de liberação

- Começar com **001 → 002 → 010** para entregar seleção ajustável por mouse e teclado. Desenvolver **009** em paralelo para que o usuário consiga recuperar falhas de permissão. Entregar **007** e **008** após verificar as opções expostas pelo portal em cada ambiente.
- Antecipar **051** antes de implementar **048**. A biblioteca começa desativada e precisa oferecer controles de armazenamento desde sua primeira liberação. Validar retenção e backup antes de **098**.
- Usar **012, 013, 015 e 046** para conferir o que efetivamente será compartilhado. Verificar que pixels cobertos pela máscara opaca não estão presentes no arquivo ou no conteúdo enviado.
- Validar captura, atalhos, múltiplos monitores e áudio nos ambientes Linux afetados, incluindo GNOME e KDE em Wayland e uma sessão X11. Testar compositor wlroots quando houver integração específica. Registrar as limitações observadas por ambiente.
- Rodar `pnpm check`, `pnpm build` e `cargo test --manifest-path src-tauri/Cargo.toml` na preparação de cada entrega. Usar imagens de referência para recorte e OCR, dados fictícios para fluxos de privacidade e testes manuais nas integrações com portal, áudio e empacotamento.

## Premissas a validar

- A precisão do recorte tem prioridade para quem usa o aplicativo com frequência. Validar com tarefas de captura fina e medir quantas tentativas são necessárias antes e depois da onda 1.
- Tabelas, texto de código e documentos justificam o investimento em OCR estruturado. Comparar resultados com um conjunto de imagens representativas e registrar as correções manuais exigidas.
- O histórico local agrega valor suficiente para justificar armazenamento persistente. Validar se usuários que o ativam reencontram capturas em tarefas reais antes de investir em sincronização.
- Pacotes, conectores e reconhecimento avançado de mídia têm custo de manutenção. Priorizar a onda 10 conforme o uso nos ambientes-alvo e a manutenção disponível.
