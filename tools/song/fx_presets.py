"""Build the native FX modules and their preset return levels for song scripts."""

_DELAY = dict(type='echoform-delay', mode='sync', divisionL='1/4', divisionR='1/8.', timeMsL=420.0,
              timeMsR=610.0, feedback=68.0, pingPong=True, width=142.0, lowCut=160.0, highCut=7800.0,
              modRate=0.38, modDepth=5.4, character='tape', drive=0.0, duckAmount=34.0, duckRelease=620.0,
              duckThresholdDb=-24.0, linkTimes=False, smearPercent=0.0, filterResonance=0.0,
              outputDb=-1.5, bypass=False)
_DELAYS = {
    'Wide Tape Echo': ({}, 0.82),
    'Clean Slap': (dict(mode='free', divisionL='1/16', divisionR='1/16', timeMsL=96.0, timeMsR=124.0,
                        feedback=18.0, pingPong=False, width=118.0, lowCut=90.0, highCut=17200.0,
                        modRate=0.12, modDepth=0.6, character='digital', duckAmount=12.0,
                        duckRelease=180.0, outputDb=-2.2), 0.72),
    'Dotted Motion': (dict(divisionL='1/8.', divisionR='1/4T', timeMsL=430.0, timeMsR=350.0, feedback=54.0,
                           width=168.0, lowCut=240.0, highCut=9600.0, modRate=0.74, modDepth=2.8,
                           character='analog', smearPercent=12.0, filterResonance=10.0, duckAmount=46.0,
                           duckRelease=480.0, outputDb=-1.8), 0.78),
    'Dub Feedback': (dict(divisionL='1/4.', divisionR='1/2T', timeMsL=680.0, timeMsR=870.0, feedback=90.0,
                          width=136.0, lowCut=180.0, highCut=6000.0, modRate=0.24, modDepth=7.6,
                          character='tape', drive=32.0, smearPercent=24.0, filterResonance=38.0,
                          duckAmount=4.0, duckRelease=980.0, outputDb=0.0), 1.0),
    'Ducked Eighths': (dict(divisionL='1/8', divisionR='1/8.', timeMsL=234.0, timeMsR=351.0, feedback=47.0,
                            width=152.0, lowCut=190.0, highCut=11200.0, modRate=0.18, modDepth=1.2,
                            character='digital', duckAmount=72.0, duckRelease=340.0, outputDb=-1.0), 0.86),
    'Endless Wash': (dict(mode='free', divisionL='1/2', divisionR='1/2.', timeMsL=980.0, timeMsR=1330.0,
                          feedback=110.0, width=188.0, lowCut=420.0, highCut=5200.0, modRate=0.11,
                          modDepth=9.8, character='tape', smearPercent=45.0, filterResonance=18.0,
                          duckAmount=6.0, duckRelease=1900.0, outputDb=-7.5), 0.96),
}
_REVERB = dict(type='aetherform-reverb', spaceModel='chamber', preDelayMs=24.0, decaySeconds=2.8,
               sizePercent=68.0, character='vintage', drivePercent=0.0, widthPercent=148.0,
               lateBalancePercent=72.0, lowCutHz=180.0, highCutHz=8600.0, diffusionPercent=78.0,
               densityPercent=84.0, earlyReflectionsEnabled=True, modRateHz=0.32, modDepthPercent=18.0,
               shimmerEnabled=False, shimmerAmountPercent=24.0, shimmerIntervalSemitones=12,
               duckAmountPercent=28.0, duckReleaseMs=720.0, duckThresholdDb=-24.0,
               bassMult=1.0, trebleMult=1.0, outputDb=-1.5, bypass=False)
_REVERBS = {
    'Warm Chamber': ({}, 0.88),
    'Vocal Plate': (dict(spaceModel='plate', character='natural', preDelayMs=56.0, decaySeconds=1.9,
                         sizePercent=52.0, widthPercent=132.0, lateBalancePercent=62.0, lowCutHz=220.0,
                         highCutHz=12500.0, diffusionPercent=86.0, densityPercent=90.0, modRateHz=0.18,
                         modDepthPercent=9.0, shimmerAmountPercent=14.0, bassMult=0.65, trebleMult=1.05,
                         duckAmountPercent=46.0, duckReleaseMs=420.0, outputDb=-2.0), 0.82),
    'Dark Hall': (dict(spaceModel='hall', character='vintage', preDelayMs=38.0, decaySeconds=5.6, sizePercent=88.0,
                       widthPercent=164.0, lateBalancePercent=82.0, lowCutHz=260.0, highCutHz=4800.0,
                       diffusionPercent=70.0, densityPercent=76.0, modRateHz=0.21, modDepthPercent=24.0,
                       shimmerAmountPercent=18.0, bassMult=1.25, trebleMult=0.7, shimmerIntervalSemitones=7,
                       duckAmountPercent=18.0, duckReleaseMs=1100.0, outputDb=-3.5), 0.92),
    'Small Room': (dict(spaceModel='room', character='natural', preDelayMs=8.0, decaySeconds=0.7,
                        sizePercent=28.0, widthPercent=110.0, lateBalancePercent=48.0, lowCutHz=120.0,
                        highCutHz=14800.0, diffusionPercent=58.0, densityPercent=64.0, modRateHz=0.12,
                        modDepthPercent=4.0, shimmerAmountPercent=0.0, bassMult=0.75, trebleMult=0.85,
                        duckAmountPercent=12.0, duckReleaseMs=220.0, outputDb=-1.0), 0.74),
    'Ambient Bloom': (dict(spaceModel='hall', character='bloom', preDelayMs=72.0, decaySeconds=9.5,
                           sizePercent=96.0, widthPercent=188.0, lateBalancePercent=91.0, lowCutHz=340.0,
                           highCutHz=7200.0, diffusionPercent=94.0, densityPercent=98.0, modRateHz=0.14,
                           modDepthPercent=42.0, shimmerEnabled=True, shimmerAmountPercent=38.0,
                           bassMult=1.15, trebleMult=0.8, duckAmountPercent=8.0, duckReleaseMs=1800.0,
                           outputDb=-5.2), 0.96),
    'Shimmer Cloud': (dict(spaceModel='hall', character='bloom', preDelayMs=84.0, decaySeconds=12.4,
                           sizePercent=100.0, widthPercent=196.0, lateBalancePercent=94.0, lowCutHz=460.0,
                           highCutHz=9800.0, diffusionPercent=98.0, densityPercent=100.0,
                           earlyReflectionsEnabled=False, modRateHz=0.1, modDepthPercent=36.0,
                           shimmerEnabled=True, shimmerAmountPercent=72.0, bassMult=0.6, trebleMult=1.1,
                           duckAmountPercent=4.0, duckReleaseMs=2200.0, outputDb=-6.0), 0.98),
    'Endless Cathedral': (dict(spaceModel='hall', character='bloom', preDelayMs=110.0, decaySeconds=30.0,
                               sizePercent=100.0, widthPercent=200.0, lateBalancePercent=96.0, lowCutHz=420.0,
                               highCutHz=5600.0, diffusionPercent=100.0, densityPercent=100.0,
                               earlyReflectionsEnabled=False, modRateHz=0.08, modDepthPercent=55.0,
                               shimmerEnabled=True, shimmerAmountPercent=84.0, shimmerIntervalSemitones=19,
                               bassMult=1.35, trebleMult=0.65, duckAmountPercent=0.0, duckReleaseMs=2500.0,
                               outputDb=-7.0), 1.0),
}


_DRIVE = dict(type='emberform-drive', shape='tube', driveDb=12.0, asymmetryPercent=20.0, lowCutHz=90.0,
              highCutHz=12000.0, bits=8, crushRateHz=11025.0, widthPercent=100.0, duckAmountPercent=0.0,
              duckReleaseMs=250.0, duckThresholdDb=-24.0, levelMatch=True, outputDb=0.0, bypass=False)
_DRIVES = {
    'Warm Tube': ({}, 0.45),
    'Tape Glue': (dict(shape='tape', driveDb=9.0, asymmetryPercent=10.0, lowCutHz=30.0, highCutHz=15000.0), 0.35),
    'Drum Crunch': (dict(shape='overdrive', driveDb=24.0, asymmetryPercent=0.0, lowCutHz=120.0,
                         highCutHz=9000.0), 0.40),
    'Bass Grit': (dict(shape='fuzz', driveDb=15.0, asymmetryPercent=30.0, lowCutHz=220.0, highCutHz=5500.0,
                       widthPercent=0.0), 0.50),
    'Fuzz Wall': (dict(shape='fuzz', driveDb=30.0, asymmetryPercent=40.0, lowCutHz=160.0, highCutHz=7000.0,
                       widthPercent=140.0, outputDb=-1.0), 0.50),
    'Industrial Clip': (dict(shape='hard-clip', driveDb=30.0, asymmetryPercent=0.0, lowCutHz=200.0,
                             highCutHz=11000.0, outputDb=-1.5), 0.45),
    'Telephone': (dict(shape='overdrive', driveDb=18.0, asymmetryPercent=15.0, lowCutHz=600.0,
                       highCutHz=3200.0, widthPercent=0.0), 0.55),
    'Octave Up': (dict(shape='rectifier', driveDb=6.0, asymmetryPercent=0.0, lowCutHz=300.0,
                       highCutHz=9000.0, widthPercent=120.0), 0.35),
    'Wavefolder': (dict(shape='foldback', driveDb=15.0, asymmetryPercent=15.0, lowCutHz=180.0,
                        highCutHz=10000.0, widthPercent=150.0, outputDb=-1.0), 0.40),
    'Lo-Fi Crush': (dict(shape='bitcrush', driveDb=3.0, asymmetryPercent=0.0, lowCutHz=60.0, highCutHz=8000.0,
                         bits=10, crushRateHz=16000.0), 0.45),
    '8-Bit Grit': (dict(shape='bitcrush', driveDb=6.0, asymmetryPercent=0.0, lowCutHz=150.0, highCutHz=14000.0,
                        bits=5, crushRateHz=6000.0, outputDb=-2.0), 0.40),
    'Pumping Heat': (dict(driveDb=18.0, asymmetryPercent=35.0, lowCutHz=120.0, highCutHz=10000.0,
                          widthPercent=130.0, duckAmountPercent=70.0, duckReleaseMs=180.0), 0.55),
}


def delay(preset='Wide Tape Echo', **changes):
    """An Echoform delay module from one of the application's presets, with changed keys."""
    settings, level = _DELAYS[preset]
    return dict(_DELAY, **{**settings, **changes}, _return=level)


def reverb(preset='Warm Chamber', **changes):
    """An Aetherform reverb module from one of the application's presets, with changed keys."""
    settings, level = _REVERBS[preset]
    return dict(_REVERB, **{**settings, **changes}, _return=level)


def drive(preset='Warm Tube', **changes):
    """An Emberform drive module from one of the application's presets, with changed keys."""
    settings, level = _DRIVES[preset]
    return dict(_DRIVE, **{**settings, **changes}, _return=level)
