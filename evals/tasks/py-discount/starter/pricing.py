def final_price(subtotal):
    # tiers: >=100 -> 10% off, >=500 -> 20% off; round to 2dp
    if subtotal > 500:
        rate = 0.20
    elif subtotal > 100:
        rate = 0.10
    else:
        rate = 0.0
    return int(subtotal * (1 - rate) * 100) / 100
