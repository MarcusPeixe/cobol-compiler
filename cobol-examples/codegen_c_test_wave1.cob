       IDENTIFICATION DIVISION.
       PROGRAM-ID. WAVE1-C.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-I          PIC S9(2) VALUE 0.
       01  WS-J          PIC S9(2) VALUE 0.
       01  WS-SUM        PIC S9(4) VALUE 0.
       01  WS-NEG        PIC S9(2) VALUE -2.
       01  WS-AGE        PIC 9(2) VALUE 25.
       01  WS-CODE       PIC X(1) VALUE "B".
       01  WS-TAB.
           05 WS-ELEM OCCURS 3 TIMES INDEXED BY WS-IDX PIC X(1).
       PROCEDURE DIVISION.
       MAIN-SEC SECTION.
       MAIN-PARA.
           PERFORM STEP-P 3 TIMES.
           PERFORM STEP-P 0 TIMES.
           PERFORM STEP-P WS-NEG TIMES.
           DISPLAY "T1=" WS-SUM.

           MOVE 0 TO WS-SUM.
           PERFORM 3 TIMES
               ADD 10 TO WS-SUM
               IF WS-SUM = 21
                   EXIT PERFORM CYCLE
               END-IF
               ADD 1 TO WS-SUM
           END-PERFORM.
           DISPLAY "T2=" WS-SUM.

           MOVE 0 TO WS-SUM.
           PERFORM
               ADD 5 TO WS-SUM
               EXIT PERFORM
               ADD 99 TO WS-SUM
           END-PERFORM.
           DISPLAY "T3=" WS-SUM.

           MOVE 0 TO WS-SUM.
           PERFORM VARYING WS-I FROM 1 BY 1 UNTIL WS-I > 5
               IF WS-I = 2
                   EXIT PERFORM CYCLE
               END-IF
               IF WS-I = 4
                   EXIT PERFORM
               END-IF
               ADD WS-I TO WS-SUM
           END-PERFORM.
           DISPLAY "T4=" WS-SUM.

           MOVE 0 TO WS-SUM.
           PERFORM VARYING WS-I FROM 3 BY -1 UNTIL WS-I < 1
               ADD WS-I TO WS-SUM
           END-PERFORM.
           DISPLAY "T5=" WS-SUM.

           MOVE 0 TO WS-SUM.
           PERFORM ADD-PAIR
               VARYING WS-I FROM 1 BY 1 UNTIL WS-I > 2
               AFTER WS-J FROM 1 BY 1 UNTIL WS-J > 3.
           DISPLAY "T6=" WS-SUM.

           MOVE 0 TO WS-SUM.
           PERFORM VARYING WS-IDX FROM 1 BY 1 UNTIL WS-IDX > 3
               ADD WS-IDX TO WS-SUM
           END-PERFORM.
           DISPLAY "T7=" WS-SUM.

           MOVE 1 TO WS-I.
           MOVE 0 TO WS-SUM.
           PERFORM UNTIL WS-I > 5
               ADD 1 TO WS-I
               IF WS-I = 3
                   EXIT PERFORM CYCLE
               END-IF
               IF WS-I = 5
                   EXIT PERFORM
               END-IF
               ADD WS-I TO WS-SUM
           END-PERFORM.
           DISPLAY "T8=" WS-SUM.

           MOVE 1 TO WS-I.
           PERFORM THRU-A THRU THRU-EXIT 2 TIMES.
           PERFORM THRU-A THRU THRU-EXIT UNTIL WS-I > 4.
           PERFORM THRU-A THRU THRU-EXIT
               VARYING WS-I FROM 10 BY 1 UNTIL WS-I > 10.

           PERFORM EARLY-PARA.

           EVALUATE TRUE
               WHEN WS-AGE < 18
                   DISPLAY "EV1=MINOR"
               WHEN WS-AGE >= 18 AND WS-AGE <= 30
                   DISPLAY "EV1=ADULT"
               WHEN OTHER
                   DISPLAY "EV1=OTHER"
           END-EVALUATE.

           EVALUATE FALSE
               WHEN WS-AGE < 18
                   DISPLAY "EV2=NOT-MINOR"
               WHEN OTHER
                   DISPLAY "EV2=OTHER"
           END-EVALUATE.

           EVALUATE WS-AGE ALSO WS-CODE
               WHEN 1 THRU 17 ALSO ANY
                   DISPLAY "EV3=YOUNG"
               WHEN 20 THRU 30 ALSO "A"
               WHEN 20 THRU 30 ALSO "B"
                   DISPLAY "EV3=MATCH"
               WHEN OTHER
                   DISPLAY "EV3=OTHER"
           END-EVALUATE.

           EVALUATE WS-AGE
               WHEN LESS 18
                   DISPLAY "EV4=LESS18"
               WHEN >= 25
                   DISPLAY "EV4=GE25"
               WHEN OTHER
                   DISPLAY "EV4=OTHER"
           END-EVALUATE.

           GO TO END-SEC.
           DISPLAY "SKIPPED".
       STEP-P.
           ADD 2 TO WS-SUM.
       ADD-PAIR.
           ADD WS-I TO WS-SUM.
           ADD WS-J TO WS-SUM.
       EARLY-PARA.
           DISPLAY "EARLY-1".
           EXIT PARAGRAPH.
           DISPLAY "EARLY-BAD".
       THRU-A.
           DISPLAY "THRU=" WS-I.
           ADD 1 TO WS-I.
           IF WS-I = 2
               GO TO THRU-EXIT
           END-IF.
           DISPLAY "THRU-B=" WS-I.
       THRU-EXIT.
           EXIT.
       END-SEC SECTION.
       END-PARA.
           DISPLAY "BYE".
           STOP RUN.
