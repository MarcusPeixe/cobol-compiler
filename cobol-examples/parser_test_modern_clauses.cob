       IDENTIFICATION DIVISION.
       PROGRAM-ID. MODERN-CLAUSES.
       ENVIRONMENT DIVISION.
       CONFIGURATION SECTION.
       SPECIAL-NAMES.
           DECIMAL-POINT IS COMMA.
       INPUT-OUTPUT SECTION.
       FILE-CONTROL.
           SELECT LINE-FILE ASSIGN TO "LINES.DAT"
               ORGANIZATION IS LINE SEQUENTIAL.
       DATA DIVISION.
       FILE SECTION.
       FD  LINE-FILE.
       01  LINE-REC PIC X(20).
       WORKING-STORAGE SECTION.
       01  WS-X PIC 9(2) VALUE 5.
       01  WS-Y PIC 9(2) VALUE 10.
       PROCEDURE DIVISION.
           *> Standalone inline comment
           DISPLAY "A *> B". *> Trailing inline comment
           IF WS-X EQUAL 5 AND WS-Y IS NOT EQUAL TO 5
               PERFORM SEC-ONE
           END-IF
           IF WS-Y GREATER THAN OR EQUAL TO 10 AND WS-X LESS THAN 9
               IF WS-X NOT = 0
                   DISPLAY "OK"
               END-IF
           END-IF
           STOP RUN.
       SEC-ONE SECTION.
           DISPLAY "IN-SEC".
       SEC-ONE-EXIT.
           EXIT.
