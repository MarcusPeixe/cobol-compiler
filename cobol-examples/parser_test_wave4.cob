       IDENTIFICATION DIVISION.
       PROGRAM-ID. WAVE4P.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-X9            PIC X(09) VALUE "DESCRICAO".
       01  WS-DATE          PIC 9(8) VALUE 20261207.
       01  WS-MM            PIC X(2) VALUE SPACES.
       01  WS-OUT           PIC 9(3)V99 VALUE ZEROS.
       01  WS-CNT           PIC 9(2) VALUE ZEROS.
       01  WS-G1.
           05 G-NUM         PIC 9(2) VALUE 12.
       01  WS-G2.
           05 G-NUM         PIC 9(2) VALUE ZEROS.
       PROCEDURE DIVISION.
       MAIN-PARA.
           MOVE WS-DATE(5:2) TO WS-MM.
           MOVE CORRESPONDING WS-G1 TO WS-G2.
           COMPUTE WS-OUT ROUNDED = 1.236
               ON SIZE ERROR DISPLAY "ERR"
               NOT ON SIZE ERROR DISPLAY "OK"
           END-COMPUTE.
           ADD 90 TO G-NUM OF WS-G2
               SIZE ERROR DISPLAY "BIG"
               NOT SIZE ERROR DISPLAY "SMALL"
           END-ADD.
           INSPECT FUNCTION REVERSE(WS-X9) TALLYING WS-CNT
               FOR LEADING SPACES.
           EVALUATE G-NUM OF WS-G1
               WHEN LESS 18 DISPLAY "LOW"
               WHEN IS NOT NUMERIC DISPLAY "BAD"
               WHEN OTHER DISPLAY "OTHER"
           END-EVALUATE.
           PERFORM CHECK-EXIT.
           STOP RUN.
       CHECK-EXIT.
           EXIT PARAGRAPH.
