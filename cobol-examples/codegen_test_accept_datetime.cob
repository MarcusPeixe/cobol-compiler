       IDENTIFICATION DIVISION.
       PROGRAM-ID. DTACCEPT.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-DATE6         PIC 9(6).
       01  WS-DATE8         PIC 9(8).
       01  WS-DAY5          PIC 9(5).
       01  WS-DAY7          PIC 9(7).
       01  WS-DOW           PIC 9(1).
       01  WS-TIME          PIC X(8).
       PROCEDURE DIVISION.
           ACCEPT WS-DATE6 FROM DATE.
           ACCEPT WS-DATE8 FROM DATE YYYYMMDD.
           ACCEPT WS-DAY5 FROM DAY.
           ACCEPT WS-DAY7 FROM DAY YYYYDDD.
           ACCEPT WS-DOW FROM DAY-OF-WEEK.
           ACCEPT WS-TIME FROM TIME.
           DISPLAY "D6=" WS-DATE6.
           DISPLAY "D8=" WS-DATE8.
           DISPLAY "DAY5=" WS-DAY5.
           DISPLAY "DAY7=" WS-DAY7.
           DISPLAY "DOW=" WS-DOW.
           DISPLAY "TM=" WS-TIME.
           STOP RUN.
