# cobol-exemplos
Exemplos de programas em Cobol

Para programar sugiro: o ***OpenCobolIDE*** ou o ***Visual Studio Code***

Compilo com o gnu-cobol usando a seguinte command line:
```
cobc -x -o bin/prog001_nomeprog -std=default prog001_nomeprog.cob && ./bin/prog001_nomeprog
```

## Programas Disponíveis

| Aplicativos             |  Descrição                                            |   Funcionalidades da Linguagem Cobol |
|-------------------------|-------------------------------------------------------|--------------------------------------|
| prog001_divisoes.cob	  | Divisões de um programa cobol.                        | Divisions, Sections, ....
| prog002_operacoes.cob	  | Operações aritméticas em um program cobol.            | Adição, Subtração, Multiplicação e Divisão| em Cobol|
| prog003_calculadora.cob	| Exemplo prático de programa ***Calculadora***.       | Leitura e Manipulação de Strings,  Operações aritméticas|
| prog004_folha_pgto.cob	| Exemplo prático de programa ***Folha de Pagamento***. | Estrutura de Dados em programas Cobol.|
| prog005_strings.cob	    | Manipulação de Strings                                | Leitura e Manipulação de Strings|
| prog006_files.cob	      | Manipulação de Arquivos                               | Manipulação de Arquivos|
| prog007_loja.cob        | Exemplo prático de programa de Cadastro de Produtos   | Leitura e Manipulação de Strings, Manipulação de Arquivos|

## Programas de teste do compilador

Os seguintes programas exercitam falhas esperadas em cada etapa e têm snapshots
em `tests/`:

| Programa | Etapa exercitada |
| --- | --- |
| `lexer_test_failure.cob` | Lexing: caractere ilegal |
| `parser_test_failure.cob` | Parsing: sintaxe não suportada |
| `semantic_test_failure.cob` | Análise semântica: identificador indefinido |
| `codegen_test_failure.cob` | Geração de código: comando `CALL` não suportado |
