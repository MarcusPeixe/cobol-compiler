       IDENTIFICATION DIVISION.
       PROGRAM-ID. WAVE4C.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-X9            PIC X(09) VALUE "DESCRICAO".
       01  WS-DATE          PIC 9(8) VALUE 20261207.
       01  WS-MM            PIC X(2) VALUE SPACES.
       01  WS-STR           PIC X(12) VALUE "ABC         ".
       01  WS-CNT           PIC 9(2) VALUE ZEROS.
       01  WS-ORD           PIC 9(3) VALUE ZEROS.
       01  WS-MOD           PIC 9(3) VALUE ZEROS.
       01  WS-IOD1          PIC 9(8) VALUE ZEROS.
       01  WS-IOD2          PIC 9(8) VALUE ZEROS.
       01  WS-N1            PIC 9(3)V9(3) VALUE 1.236.
       01  WS-N2            PIC 9(3)V9(3) VALUE 1.234.
       01  WS-OUT           PIC 9(3)V99 VALUE ZEROS.
       01  WS-W1            PIC 9(9)V999 VALUE 1.237.
       01  WS-W2            PIC 9(9)V999 VALUE 2.789.
       01  WS-WOUT          PIC 9(9)V99 VALUE ZEROS.
       01  WS-WDIV          PIC 9(9)V99 VALUE ZEROS.
       01  WS-G1.
           05 F1            PIC 9(2) VALUE 12.
           05 FILLER        PIC X VALUE "A".
           05 SUB.
              10 S1         PIC X(3) VALUE "YES".
       01  WS-G2.
           05 FILLER        PIC X VALUE "Z".
           05 F1            PIC 9(2) VALUE ZEROS.
           05 SUB.
              10 S1         PIC X(3) VALUE "NO ".
       01  WS-SMALL         PIC 9(2) VALUE 10.
       01  WS-AGE           PIC 9(2) VALUE 15.
       01  WS-TEXT          PIC X(3) VALUE "ABC".
       PROCEDURE DIVISION.
           DISPLAY "X9=" WS-X9.
           MOVE WS-DATE(5:2) TO WS-MM.
           DISPLAY "MM=" WS-MM.
           INSPECT FUNCTION REVERSE(WS-STR) TALLYING WS-CNT
               FOR LEADING SPACES.
           DISPLAY "REV=" WS-CNT.
           COMPUTE WS-ORD = FUNCTION ORD("A").
           COMPUTE WS-MOD = FUNCTION MOD(17, 5).
           COMPUTE WS-IOD1 = FUNCTION INTEGER-OF-DATE(20000101).
           COMPUTE WS-IOD2 = FUNCTION INTEGER-OF-DATE(16010101).
           DISPLAY "ORD=" WS-ORD " MOD=" WS-MOD.
           DISPLAY "IOD=" WS-IOD1 "|" WS-IOD2.
           COMPUTE WS-OUT ROUNDED = WS-N1.
           DISPLAY "R1=" WS-OUT.
           COMPUTE WS-OUT ROUNDED = WS-N2.
           DISPLAY "R2=" WS-OUT.
           COMPUTE WS-WOUT ROUNDED = WS-W1 + WS-W2.
           DISPLAY "WR=" WS-WOUT.
           COMPUTE WS-WDIV ROUNDED = WS-W1 / 2.
           DISPLAY "WD=" WS-WDIV.
           MOVE CORRESPONDING WS-G1 TO WS-G2.
           DISPLAY "CORR=" WS-G2.
           ADD 95 TO WS-SMALL
               ON SIZE ERROR DISPLAY "OVF=YES"
               NOT SIZE ERROR DISPLAY "OVF=NO"
           END-ADD.
           ADD 5 TO WS-SMALL
               ON SIZE ERROR DISPLAY "NOOVF=ERR"
               NOT SIZE ERROR DISPLAY "NOOVF=OK|" WS-SMALL
           END-ADD.
           EVALUATE WS-AGE
               WHEN LESS 18 DISPLAY "E1=MINOR"
               WHEN GREATER 31 DISPLAY "E1=OLD"
               WHEN OTHER DISPLAY "E1=OTHER"
           END-EVALUATE.
           EVALUATE WS-TEXT
               WHEN IS NOT NUMERIC DISPLAY "E2=NOTNUM"
               WHEN OTHER DISPLAY "E2=NUM"
           END-EVALUATE.
           PERFORM EARLY-PARA.
           STOP RUN.
       EARLY-PARA.
           DISPLAY "PARA=START".
           EXIT PARAGRAPH.
           DISPLAY "PARA=BAD".
