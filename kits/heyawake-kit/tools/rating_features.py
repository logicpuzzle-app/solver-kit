"""難易度の手順特徴とはしご v1 の表示名。"""
import functools


@functools.lru_cache(None)
def mis(rows):
    """マスの集まりに、隣り合わずに置ける黒の最大数。"""
    grid = [[c == '1' for c in row] for row in rows]
    if len(grid[0]) > len(grid):
        grid = [list(column) for column in zip(*grid)]
    width = len(grid[0])
    if width > 12:
        even = sum(v and (x + y) % 2 == 0 for y, row in enumerate(grid) for x, v in enumerate(row))
        return max(even, sum(map(sum, grid)) - even)
    masks = [mask for mask in range(1 << width) if not mask & (mask << 1)]
    best = {0: 0}
    for row in grid:
        allowed = sum(1 << x for x, present in enumerate(row) if present)
        next_row = {}
        for mask in masks:
            if mask & ~allowed:
                continue
            previous = max((score for prev, score in best.items() if not prev & mask), default=None)
            if previous is not None:
                next_row[mask] = previous + mask.bit_count()
        best = next_row
    return max(best.values())


def shape(move):
    key = (move.get('residual') or {}).get('key') or (move.get('seed') or {}).get('key')
    if not key:
        return None
    rows = tuple(key['cells']) if key.get('cells') else ('1' * key['b'],) * key['a']
    return sum(row.count('1') for row in rows), max(0, mis(rows) - key['n'])


SIZE = [5, 7, 10, 13, 17, 21, 31]
SLACK = [1, 2, 3, 4]
RND = [1, 2, 3, 4, 6]
TAU = [0, 1, 2, 3]
ROOT_COUNTS = {'HC': 'n_HC', 'HN1+2': 'n_HN1', 'HN3': 'n_HN3'}


def move_features(moves):
    counts = {}

    def add(key):
        counts[key] = counts.get(key, 0) + 1

    def record_max(key, value):
        counts[key] = max(counts.get(key, 0), value)

    def thresholds(prefix, family, value, cuts):
        for cut in cuts:
            if value >= cut:
                add(f'{prefix}{cut}')
                add(f'{prefix}{cut}_{family}')

    for move in moves:
        stage = move['stage']
        family = stage[:3] if stage.startswith('H1') else stage[:2]
        if stage in ROOT_COUNTS:
            add(ROOT_COUNTS[stage])
        elif family.startswith('H1'):
            add(f'n_{family}')
        elif family in ('H2', 'H3', 'H4'):
            add(f'n_{family}')
            add('n_shape')
            sizes = shape(move)
            if sizes:
                size, slack = sizes
                record_max('size_max', size)
                record_max(f'size_max_{family}', size)
                record_max('slack_max', slack)
                thresholds('size', family, size, SIZE)
                thresholds('slack', family, slack, SLACK)
                if stage in ('H2b', 'H2c', 'H3b', 'H3c'):
                    add('rare')
                if stage in ('H2c', 'H3c'):
                    add('rare_c')
        elif family in ('H5', 'H6', 'H7'):
            rounds = move.get('rounds') or 1
            add(f'n_{family}')
            add('n_read')
            record_max('rnd_max', rounds)
            record_max(f'rnd_max_{family}', rounds)
            thresholds('rnd', family, rounds, RND)
        elif family in ('HM', 'HP'):
            if family == 'HM':
                tau = (move.get('hm') or {}).get('room_state', {}).get('tau') or 0
            else:
                tau = (move.get('penalty') or {}).get('tau') or 0
            add(f'n_{family}')
            add('n_tau')
            record_max('tau_max', tau + 1)
            thresholds('tau', family, tau, TAU)
        else:
            add(f'n_{family}' if family in ('H8', 'H9', 'HX') else 'n_other')
    return counts


GROUPS = {
    '基本': ['n_H1a', 'n_H1b', 'n_H1c', 'n_H1d'],
    '段ごとの回数': ['n_H2', 'n_H3', 'n_H4', 'n_shape', 'n_H5', 'n_H6', 'n_H7', 'n_read', 'n_HM', 'n_HP', 'n_tau', 'n_H9', 'n_H8', 'n_HX', *ROOT_COUNTS.values()],
    '大きさ': ['size_max', 'size_max_H2', 'size_max_H3', 'size_max_H4'] + ['size%d' % t for t in SIZE] + ['size%d_%s' % (t, f) for t in SIZE for f in ('H2', 'H3', 'H4')] + ['rare', 'rare_c'],
    '巡数': ['rnd_max', 'rnd_max_H5', 'rnd_max_H6', 'rnd_max_H7'] + ['rnd%d' % t for t in RND] + ['rnd%d_%s' % (t, f) for t in RND for f in ('H5', 'H6', 'H7')],
    '余り(形)': ['slack_max'] + ['slack%d' % t for t in SLACK] + ['slack%d_%s' % (t, f) for t in SLACK for f in ('H2', 'H3', 'H4')],
    '余り(勘定)': ['tau_max'] + ['tau%d' % t for t in TAU] + ['tau%d_%s' % (t, f) for t in TAU for f in ('HM', 'HP')],
}


def top(move):
    stage = move['stage']
    family = stage[:2]
    rounds = move.get('rounds') or 1
    if family == 'H1':
        return 1, 0, '基本'
    if stage in ROOT_COUNTS:
        return move['level'], 0, '分断の予約' if stage == 'HC' else '領域の勘定'
    if family in ('H2', 'H3'):
        size = (shape(move) or (0, 0))[0]
        level = next((level for limit, level in ((9, 2), (16, 3), (20, 5), (30, 6))
                      if size <= limit), 8)
        name = '定石' if family == 'H2' else '残りの形'
        return level, size, f'{name} {size} マス'
    if stage == 'H4L':
        return 6, 0, '部屋と周り(長い)'
    if family == 'H5':
        return min(3 + rounds, 6), rounds, f'短い読み {rounds} 巡'
    if family == 'H6':
        return (6 if rounds <= 2 else 7), rounds, f'どっちにしても {rounds} 巡'
    if family == 'H7':
        return 7, rounds, f'1 マスの仮定 {rounds} 巡'
    return {
        'H4': (2, 0, '部屋と周り'),
        'H8': (8, 0, '場合分け'),
        'H9': (8, 0, '全体の読み'),
        'HM': (9, 0, '大部屋の最大充填'),
        'HP': (9, 0, '余裕値の勘定'),
    }.get(stage if family == 'H4' else family, (10, 0, '借り(手筋で進めず)'))
