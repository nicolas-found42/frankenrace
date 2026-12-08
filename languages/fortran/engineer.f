      DOUBLE PRECISION FUNCTION CORNER(KAPPA)
C     KAPPA is the maximum absolute curvature of the approaching bend.
      DOUBLE PRECISION KAPPA, PACE
      PACE = 610.0D0 / (1.0D0 + 155.0D0 * DABS(KAPPA))
      CORNER = DMAX1(315.0D0, DMIN1(595.0D0, PACE))
      END
