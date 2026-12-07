       IDENTIFICATION DIVISION.
       PROGRAM-ID. WAVE2-TEST.
       ENVIRONMENT DIVISION.
       CONFIGURATION SECTION.
       SPECIAL-NAMES.
           DECIMAL-POINT IS COMMA.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-DASH   PIC X(5) VALUE ALL "-".
       01  WS-RATE   PIC 9(2)V99 COMP-3 VALUE 5,37.
       01  WS-COMP   PIC 9(3) COMP VALUE 12.
       01  WS-STATE  PIC X VALUE "N".
           88 ST-OK  VALUE "Y".
       01  WS-STR    PIC X(4) VALUE "1234".
       01  WS-ALPHA  PIC X(4) VALUE "Ab c".
       01  WS-I      PIC 9 VALUE 0.
       01  WS-REC.
           05 REC-TXT PIC X(4) VALUE "ABCD".
           05 REC-NUM PIC 9(3) VALUE 123.
       PROCEDURE DIVISION.
           DISPLAY WS-DASH
           DISPLAY WS-RATE
           DISPLAY WS-COMP
           IF ((WS-COMP EQUAL 12) OR (WS-COMP EQUAL 99)) THEN
               DISPLAY "PAREN-THEN"
           END-IF
           IF WS-STR IS NUMERIC AND WS-ALPHA IS NOT NUMERIC
               DISPLAY "NUM-OK"
           END-IF
           IF WS-ALPHA IS ALPHABETIC
               DISPLAY "ALPHA-OK"
           END-IF
           SET ST-OK TO TRUE
           IF ST-OK
               DISPLAY "SET88=" WS-STATE
           END-IF
           DISPLAY "LEN=" FUNCTION LENGTH(WS-DASH)
           COMPUTE WS-I = LENGTH OF WS-STR
           DISPLAY "LENOF=" WS-I
           PERFORM VARYING WS-I FROM 1 BY 1 UNTIL WS-I > 5
               IF WS-I = 2
                   EXIT PERFORM CYCLE
               END-IF
               IF WS-I = 4
                   EXIT PERFORM
               END-IF
               DISPLAY "LOOP=" WS-I
           END-PERFORM
           INITIALIZE WS-REC
               REPLACING ALPHANUMERIC BY "*"
                         NUMERIC BY 9.
           DISPLAY "INIT=" REC-TXT "|" REC-NUM
           STOP RUN.
