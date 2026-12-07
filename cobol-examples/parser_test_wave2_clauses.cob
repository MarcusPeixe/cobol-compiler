       IDENTIFICATION DIVISION.
       PROGRAM-ID. WAVE2-CLAUSES.
       ENVIRONMENT DIVISION.
       CONFIGURATION SECTION.
       SPECIAL-NAMES.
           DECIMAL-POINT IS COMMA.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-DASH    PIC X(5) VALUE ALL "-".
       01  WS-RATE    PIC 9(2)V99 COMP-3 VALUE 5,37.
       01  WS-STATE   PIC X VALUE "N".
           88 ST-OK   VALUE "Y".
       01  WS-TBL.
           05 WS-ROW  OCCURS 3 TIMES
                      ASCENDING KEY IS WS-K
                      INDEXED BY IDX.
              10 WS-K PIC 9(2) COMP.
       PROCEDURE DIVISION.
           IF ((WS-RATE = 5,37) OR (WS-K(1) IS NUMERIC)) THEN
               SET ST-OK TO TRUE
               COMPUTE WS-K(1) = LENGTH OF WS-DASH
           END-IF
           PERFORM VARYING IDX FROM 1 BY 1 UNTIL IDX > 3
               IF IDX = 2
                   EXIT PERFORM CYCLE
               END-IF
               IF IDX = 3
                   EXIT PERFORM
               END-IF
           END-PERFORM
           INITIALIZE WS-TBL
               REPLACING NUMERIC BY 0
           STOP RUN.
