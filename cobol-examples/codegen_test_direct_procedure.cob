       IDENTIFICATION DIVISION.
       PROGRAM-ID. DIRECT-PROC.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-LINE.
           05 WS-A   PIC X(2) VALUE "OK".
           05 FILLER PIC X(1) VALUE "-".
           05 WS-B   PIC 9(2) VALUE 12.
           05 FILLER PIC X(1) VALUE "!".
       PROCEDURE DIVISION.
           *> Direct statements without a paragraph header
           DISPLAY WS-LINE.
           IF WS-B EQUAL 12 AND WS-A NOT = "NO"
               DISPLAY "EQ-OK"
           END-IF
           IF WS-B GREATER THAN 10 AND WS-B LESS THAN OR EQUAL TO 12
               DISPLAY "CMP-OK"
           END-IF
           PERFORM WORK-SEC
           PERFORM WORK-SEC THRU WORK-EXIT
           STOP RUN.
       WORK-SEC SECTION.
           DISPLAY "IN-SEC".
       WORK-EXIT.
           DISPLAY "SEC-EXIT".
