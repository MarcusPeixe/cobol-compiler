       IDENTIFICATION DIVISION.
       PROGRAM-ID. WAVE3-C.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-A          PIC 9(2) VALUE 0.
       01  WS-B          PIC 9(2) VALUE 10.
       01  WS-OUT        PIC X(10) VALUE SPACES.
       01  WS-SRC        PIC X(6) VALUE "AbCdEf".
       01  WS-LEN        PIC 9(2) VALUE 0.
       01  WS-MOD        PIC S9(3) VALUE 0.
       01  WS-U-SRC      PIC X(7) VALUE "12,,34 ".
       01  WS-U1         PIC 9(3) VALUE 0.
       01  WS-U2         PIC 9(3) VALUE 0.
       01  WS-U3         PIC 9(3) VALUE 0.
       01  WS-DESC-TAB.
           05 WS-DESC-ROW OCCURS 4 TIMES
              DESCENDING KEY IS WS-DK
              INDEXED BY WS-DI.
              10 WS-DK    PIC 9(2).
              10 WS-DV    PIC X(1).
       PROCEDURE DIVISION.
       MAIN-PARA.
           COMPUTE WS-A = 10 / 0
               ON SIZE ERROR DISPLAY "CMP-DZ=OK"
               NOT ON SIZE ERROR DISPLAY "CMP-DZ=BAD"
           END-COMPUTE.
           COMPUTE WS-A = 90 + 20
               ON SIZE ERROR DISPLAY "CMP-OV=OK|" WS-A
               NOT ON SIZE ERROR DISPLAY "CMP-OV=BAD"
           END-COMPUTE.
           COMPUTE WS-A = (2 ** 3) + 1
               ON SIZE ERROR DISPLAY "CMP-POW=BAD"
               NOT ON SIZE ERROR DISPLAY "CMP-POW=OK|" WS-A
           END-COMPUTE.
           SUBTRACT 2 FROM WS-B
               NOT ON SIZE ERROR DISPLAY "SUB=OK|" WS-B
           END-SUBTRACT.
           MULTIPLY 2 BY WS-B
               NOT ON SIZE ERROR DISPLAY "MUL=OK|" WS-B
           END-MULTIPLY.
           DIVIDE 4 INTO WS-B
               NOT ON SIZE ERROR DISPLAY "DIV=OK|" WS-B
           END-DIVIDE.
           MOVE FUNCTION LOWER-CASE(WS-SRC) TO WS-OUT.
           DISPLAY "LOW=" WS-OUT.
           DISPLAY "UP=" FUNCTION UPPER-CASE(WS-SRC).
           DISPLAY "REV=" FUNCTION REVERSE(WS-SRC).
           COMPUTE WS-LEN = FUNCTION LENGTH(WS-SRC).
           COMPUTE WS-MOD = FUNCTION MOD(-7, 3).
           IF FUNCTION ORD("A") = 66
               DISPLAY "ORD=OK|" FUNCTION LENGTH(WS-SRC) "|" WS-LEN
           END-IF.
           DISPLAY "MOD=" WS-MOD
               " IOD=" FUNCTION INTEGER-OF-DATE(20000101).
           UNSTRING WS-U-SRC DELIMITED BY ","
               INTO WS-U1 WS-U2 WS-U3
           END-UNSTRING.
           DISPLAY "UNSTR=" WS-U1 "|" WS-U2 "|" WS-U3.
           MOVE "40D30C20B10A" TO WS-DESC-TAB.
           SEARCH ALL WS-DESC-ROW
               AT END DISPLAY "DESC=BAD"
               WHEN WS-DK(WS-DI) = 20
                   DISPLAY "DESC=" WS-DI "|" WS-DV(WS-DI)
           END-SEARCH.
           STOP RUN.
