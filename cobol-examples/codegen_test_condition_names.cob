       IDENTIFICATION DIVISION.
       PROGRAM-ID. CONDITION-NAMES.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 WS-STATUS PIC X VALUE "A".
           88 WS-ACTIVE VALUE "A".
           88 WS-CLOSED VALUES "C" "X".
       01 WS-SCORE PIC 999 VALUE 75.
           88 WS-PASS VALUE 60 THRU 100.
           88 WS-PERFECT VALUE 100.
       01 WS-TABLE.
           05 WS-ENTRY PIC X OCCURS 3 TIMES.
               88 WS-ENTRY-SET VALUE "Y".
       77 WS-I PIC 9 VALUE 0.
       77 WS-OTHER PIC X VALUE "Q".
       PROCEDURE DIVISION.
       MAIN-PARA.
           IF WS-ACTIVE
               DISPLAY "ACTIVE"
           END-IF
           IF NOT WS-CLOSED
               DISPLAY "NOT CLOSED"
           END-IF
           MOVE "X" TO WS-STATUS
           IF WS-CLOSED
               DISPLAY "CLOSED"
           END-IF
           IF WS-PASS AND NOT WS-PERFECT
               DISPLAY "PASS"
           END-IF
           IF WS-OTHER = "Z" OR WS-CLOSED
               DISPLAY "OR CONDITION"
           END-IF
           MOVE "YNY" TO WS-TABLE
           PERFORM VARYING WS-I FROM 1 BY 1 UNTIL WS-I > 3
               IF WS-ENTRY-SET(WS-I)
                   DISPLAY "SET " WS-I
               END-IF
           END-PERFORM
           EVALUATE TRUE ALSO WS-SCORE
               WHEN WS-ACTIVE ALSO ANY
                   DISPLAY "WRONG ACTIVE"
               WHEN WS-CLOSED ALSO 0 THRU 59
                   DISPLAY "WRONG RANGE"
               WHEN WS-CLOSED ALSO 60 THRU 100
                   DISPLAY "CLOSED PASS"
               WHEN OTHER
                   DISPLAY "WRONG OTHER"
           END-EVALUATE
           EVALUATE WS-STATUS ALSO FALSE
               WHEN "X" ALSO WS-PERFECT
                   DISPLAY "X NOT PERFECT"
               WHEN OTHER
                   DISPLAY "WRONG"
           END-EVALUATE
           STOP RUN.
